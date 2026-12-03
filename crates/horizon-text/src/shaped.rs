//! [`CodeText`]: unwrapped code text (one row per `\n`-separated line) whose shaping is kept app-wide, across frames
//! and views, in [`ShapedLines`].
//!
//! GPUI keeps a shaped line only from one frame to the next (`LineLayoutCache` swaps its maps every frame), so a view
//! that was not drawn last frame (a page switched back to, rows scrolled back in) shapes every line again. Code is the
//! costly case. GPUI shapes a line as one CoreText font run per text run whose colour or decoration differs from the
//! previous one (a ligature never spans two colours), each in a new `CTFont` copy (alternating a hair of font size to
//! keep CoreText from merging them); with JetBrains Mono's ligature tables every such run costs 20-25 µs however
//! short, so a highlighted 60-column line of 15-20 runs takes 300-400 µs.
//!
//! Since no shaping crosses a run, a line's layout is its runs' layouts side by side. [`ShapedLines`] keeps:
//! - **tokens**: each font run's text shaped alone, by (font size, font, text). Code repeats its tokens (indents,
//!   keywords, punctuation, names), so a page never seen before mostly reuses tokens shaped for other lines;
//! - **lines**: the assembled layout, by (font size, text, font runs), so a line seen before costs one lookup.
//!
//! Neither key holds colours (they are applied when painting): a theme switch reuses everything whose run boundaries
//! do not move. Painting matches `StyledText`: the same line height (pixel-snapped), width (ceiled widest line), run
//! backgrounds, then glyphs and decorations at the text style's alignment; the glyphs sit on the web's baseline
//! ([`web_baseline_shift`]).

use gpui::{
    App, Bounds, DecorationRun, Element, ElementId, FontId, Global, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, LineLayout, Pixels, ShapedGlyph, ShapedRun, SharedString, Style, TextAlign, TextRun,
    TextSystem, Window, fill, point, px, size,
};
use rustc_hash::{FxHashMap, FxHasher};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Entries kept per generation: one not used while this many others were added is dropped (at most twice this many
/// are held; a code line's layout is a few hundred bytes to a few KB, a token's less).
const GENERATION: usize = 4096;

/// Two generations of hashed entries: the recent one is swapped out when full, so entries in use stay (a hit in the
/// older one moves it back) and the rest age out in O(1).
struct Generations<T> {
    recent: FxHashMap<u64, Vec<T>>,
    recent_len: usize,
    older: FxHashMap<u64, Vec<T>>,
}

impl<T> Default for Generations<T> {
    fn default() -> Self {
        Generations { recent: FxHashMap::default(), recent_len: 0, older: FxHashMap::default() }
    }
}

impl<T> Generations<T> {
    fn find(&mut self, hash: u64, matches: impl Fn(&T) -> bool) -> Option<&T> {
        if let Some(bucket) = self.older.get_mut(&hash)
            && let Some(ix) = bucket.iter().position(&matches)
        {
            let entry = bucket.swap_remove(ix);
            if bucket.is_empty() {
                self.older.remove(&hash);
            }
            self.insert(hash, entry);
        }
        self.recent.get(&hash)?.iter().find(|entry| matches(entry))
    }

    fn insert(&mut self, hash: u64, entry: T) {
        if self.recent_len >= GENERATION {
            self.older = std::mem::take(&mut self.recent);
            self.recent_len = 0;
        }
        self.recent.entry(hash).or_default().push(entry);
        self.recent_len += 1;
    }
}

struct Token {
    font_size: Pixels,
    font_id: FontId,
    text: Box<str>,
    layout: Arc<LineLayout>,
}

struct Line {
    font_size: Pixels,
    text: Box<str>,
    /// The font runs: (byte length, font).
    fonts: Box<[(usize, FontId)]>,
    layout: Arc<LineLayout>,
}

/// The app-wide shaping cache behind [`CodeText`] (a GPUI global; see the module docs).
#[derive(Default)]
pub struct ShapedLines {
    tokens: Generations<Token>,
    lines: Generations<Line>,
}

impl Global for ShapedLines {}

/// The font runs of `runs` as `WindowTextSystem::layout_line` builds them: consecutive runs merge when they resolve
/// to the same font and neither colour, underline nor strikethrough changes. Zero-length runs are dropped first, as
/// `StyledText` drops them. `f` gets each font run's length, font and first text run.
fn font_runs<'a>(runs: &'a [TextRun], text_system: &TextSystem, mut f: impl FnMut(usize, FontId, &'a TextRun)) {
    let mut last: Option<&TextRun> = None;
    let mut current: Option<(usize, FontId, &TextRun)> = None;
    for run in runs.iter().filter(|run| run.len > 0) {
        let decoration_changed = !last.is_some_and(|last| {
            last.color == run.color && last.underline == run.underline && last.strikethrough == run.strikethrough
        });
        if decoration_changed {
            last = Some(run);
        }
        let font_id = text_system.resolve_font(&run.font);
        match &mut current {
            Some((len, id, _)) if *id == font_id && !decoration_changed => *len += run.len,
            _ => {
                if let Some((len, id, first)) = current.take() {
                    f(len, id, first);
                }
                current = Some((run.len, font_id, run));
            }
        }
    }
    if let Some((len, id, first)) = current {
        f(len, id, first);
    }
}

fn hash_of(font_size: Pixels, text: &str, more: impl FnOnce(&mut FxHasher)) -> u64 {
    let mut hasher = FxHasher::default();
    f32::from(font_size).to_bits().hash(&mut hasher);
    text.hash(&mut hasher);
    more(&mut hasher);
    hasher.finish()
}

impl ShapedLines {
    /// The layout of one line (no `\n`) in `runs` (covering it, zero-length runs allowed).
    fn line(&mut self, text: &str, font_size: Pixels, runs: &[TextRun], window: &Window, ts: &TextSystem) -> Arc<LineLayout> {
        let hash = hash_of(font_size, text, |hasher| font_runs(runs, ts, |len, id, _| (len, id.0).hash(hasher)));
        let same_fonts = |fonts: &[(usize, FontId)]| {
            let (mut ix, mut same) = (0, true);
            font_runs(runs, ts, |len, id, _| {
                same &= fonts.get(ix) == Some(&(len, id));
                ix += 1;
            });
            same && ix == fonts.len()
        };
        if let Some(line) =
            self.lines.find(hash, |l| l.font_size == font_size && *l.text == *text && same_fonts(&l.fonts))
        {
            return line.layout.clone();
        }

        let mut fonts = Vec::new();
        let mut layout = LineLayout { font_size, len: text.len(), ..LineLayout::default() };
        // GPUI shapes every other font run a hair larger (`f32::next_up`) so CoreText keeps them apart: even runs at
        // that size, odd runs at the font size. A token is shaped alone (an even run), so an odd run's advances are
        // scaled back to the font size. Positions accumulate in f64, as CoreText's do.
        let nominal = f64::from(f32::from(font_size)) / f64::from(f32::from(font_size).next_up());
        let (mut x, mut start) = (0f64, 0);
        font_runs(runs, ts, |len, font_id, run| {
            let scale = if fonts.len() % 2 == 0 { 1. } else { nominal };
            fonts.push((len, font_id));
            let token = &text[start..start + len];
            let shaped = self.token(token, font_size, font_id, run, window);
            for shaped_run in &shaped.runs {
                let glyphs = shaped_run.glyphs.iter().map(|glyph| ShapedGlyph {
                    position: point(px((x + f64::from(f32::from(glyph.position.x)) * scale) as f32), glyph.position.y),
                    index: glyph.index + start,
                    ..glyph.clone()
                });
                match layout.runs.last_mut() {
                    Some(last) if last.font_id == shaped_run.font_id => last.glyphs.extend(glyphs),
                    _ => layout.runs.push(ShapedRun { font_id: shaped_run.font_id, glyphs: glyphs.collect() }),
                }
            }
            x += f64::from(f32::from(shaped.width)) * scale;
            layout.ascent = layout.ascent.max(shaped.ascent);
            layout.descent = layout.descent.max(shaped.descent);
            start += len;
        });
        layout.width = px(x as f32);
        let layout = Arc::new(layout);
        let line = Line { font_size, text: text.into(), fonts: fonts.into(), layout: layout.clone() };
        self.lines.insert(hash, line);
        layout
    }

    /// One font run's text shaped alone (`run` gives the font).
    fn token(&mut self, text: &str, font_size: Pixels, font_id: FontId, run: &TextRun, window: &Window) -> Arc<LineLayout> {
        let hash = hash_of(font_size, text, |hasher| font_id.0.hash(hasher));
        if let Some(token) =
            self.tokens.find(hash, |t| t.font_size == font_size && t.font_id == font_id && *t.text == *text)
        {
            return token.layout.clone();
        }
        let layout = window.text_system().layout_line(text, font_size, &[TextRun { len: text.len(), ..run.clone() }], None);
        self.tokens.insert(hash, Token { font_size, font_id, text: text.into(), layout: layout.clone() });
        layout
    }
}

/// Unwrapped code text with syntax runs, like `StyledText::new(text).with_runs(runs)` in a `whitespace_nowrap` box,
/// whose shaping is kept app-wide (see the module docs): code blocks, editor and diff rows. Font size, line height
/// and alignment come from the text style; the runs carry fonts and colours and must cover the text.
pub struct CodeText {
    text: SharedString,
    runs: Vec<TextRun>,
}

impl CodeText {
    pub fn new(text: impl Into<SharedString>, runs: Vec<TextRun>) -> Self {
        CodeText { text: text.into(), runs }
    }
}

/// How far below GPUI's baseline Chromium draws a line's (often negative): Blink rounds the font's ascent and descent
/// to whole pixels and floors the half-leading, so its baseline sits on a whole CSS pixel; GPUI centres the exact
/// metrics in the line box. Glyphs painted this much lower land on the web's device rows (JetBrains Mono 12/20: 14
/// below the line top on the web, 14.32 in GPUI, which rounds a row lower at 2x).
pub fn web_baseline_shift(ascent: Pixels, descent: Pixels, line_height: Pixels) -> Pixels {
    let (ascent, descent, line_height) = (f32::from(ascent), f32::from(descent), f32::from(line_height));
    let gpui = (line_height - ascent - descent) / 2. + ascent;
    let web = ((line_height - ascent.round() - descent.round()) / 2.).floor() + ascent.round();
    px(web - gpui)
}

/// Chromium's line-through for a line whose baseline is at `baseline`: `ascent / 3 + thickness / 2` above it, its top
/// floored and its height rounded to device pixels (at least one). Returns the top and height in px. GPUI's own
/// strikethrough sits about a pixel and a half lower (JetBrains Mono 12/20: 4 above the baseline against the web's 5).
fn web_line_through(baseline: Pixels, ascent: Pixels, thickness: Pixels, scale: f32) -> (Pixels, Pixels) {
    let top = f32::from(baseline - ascent / 3. - thickness / 2.);
    let height = (f32::from(thickness) * scale).round().max(1.);
    (px((top * scale).floor() / scale), px(height / scale))
}

/// The runs of `text[start..end]` (a line) out of `runs` (covering all of `text`), in `out`.
fn line_runs(runs: &[TextRun], start: usize, end: usize, out: &mut Vec<TextRun>) {
    out.clear();
    let mut at = 0;
    for run in runs {
        let (run_start, run_end) = (at, at + run.len);
        at = run_end;
        let len = run_end.min(end).saturating_sub(run_start.max(start));
        if len > 0 {
            out.push(TextRun { len, ..run.clone() });
        }
        if run_end >= end {
            break;
        }
    }
}

/// Byte ranges of the `\n`-separated lines (as `str::split`: a trailing newline ends with an empty line).
fn lines(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut start = 0;
    text.split('\n').map(move |line| {
        let range = (start, start + line.len());
        start += line.len() + 1;
        range
    })
}

pub struct CodeTextLayout {
    font_size: Pixels,
    line_height: Pixels,
}

impl IntoElement for CodeText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for CodeText {
    type RequestLayoutState = CodeTextLayout;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = window.pixel_snap(style.line_height.to_pixels(font_size.into(), window.rem_size()));
        let ts = cx.text_system().clone();
        let cache = cx.default_global::<ShapedLines>();
        let mut runs = Vec::new();
        let mut width = px(0.);
        let mut count = 0;
        for (start, end) in lines(&self.text) {
            count += 1;
            if start < end {
                line_runs(&self.runs, start, end, &mut runs);
                let layout = cache.line(&self.text[start..end], font_size, &runs, window, &ts);
                width = width.max(layout.width).ceil();
            }
        }
        let size = size(width, line_height * count as f32);
        let layout_id = window.request_measured_layout(Style::default(), move |_, _, _, _| size);
        (layout_id, CodeTextLayout { font_size, line_height })
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let CodeTextLayout { font_size, line_height } = *layout;
        let align = window.text_style().text_align;
        let ts = cx.text_system().clone();
        let mut runs = Vec::new();
        let mut decorations: Vec<DecorationRun> = Vec::new();
        // Line-throughs (byte range, thickness, colour), painted where Chromium draws them, not by the shaped line.
        let mut strikes: Vec<(usize, usize, Pixels, Hsla)> = Vec::new();
        let mut origin = bounds.origin;
        for (start, end) in lines(&self.text) {
            if start < end {
                line_runs(&self.runs, start, end, &mut runs);
                let shaped = cx.default_global::<ShapedLines>().line(&self.text[start..end], font_size, &runs, window, &ts);
                // `ShapedLine`'s decoration runs: one per change of colour, background or decoration.
                decorations.clear();
                strikes.clear();
                let mut at = 0;
                for run in &runs {
                    if let Some(strike) = &run.strikethrough {
                        let color = strike.color.unwrap_or(run.color);
                        match strikes.last_mut() {
                            Some(last) if last.1 == at && last.2 == strike.thickness && last.3 == color => {
                                last.1 += run.len
                            }
                            _ => strikes.push((at, at + run.len, strike.thickness, color)),
                        }
                    }
                    at += run.len;
                    match decorations.last_mut() {
                        Some(last)
                            if last.color == run.color
                                && last.background_color == run.background_color
                                && last.underline == run.underline =>
                        {
                            last.len += run.len as u32
                        }
                        _ => decorations.push(DecorationRun {
                            len: run.len as u32,
                            color: run.color,
                            background_color: run.background_color,
                            underline: run.underline,
                            strikethrough: None,
                        }),
                    }
                }
                let width = Some(bounds.size.width);
                shaped.paint_background(origin, line_height, align, width, &decorations, window, cx).ok();
                let shift = web_baseline_shift(shaped.ascent, shaped.descent, line_height);
                let glyphs = point(origin.x, origin.y + shift);
                shaped.paint(glyphs, line_height, align, width, &decorations, window, cx).ok();
                if !strikes.is_empty() {
                    // The web baseline below the line top, and the line's left edge as `ShapedLine` aligns it.
                    let baseline = (line_height - shaped.ascent - shaped.descent) / 2. + shaped.ascent + shift;
                    let left = match align {
                        TextAlign::Left => origin.x,
                        TextAlign::Center => origin.x + (bounds.size.width - shaped.width) / 2.,
                        TextAlign::Right => origin.x + bounds.size.width - shaped.width,
                    };
                    let scale = window.scale_factor();
                    for &(from, to, thickness, color) in &strikes {
                        let (top, height) = web_line_through(origin.y + baseline, shaped.ascent, thickness, scale);
                        let (x0, x1) = (left + shaped.x_for_index(from), left + shaped.x_for_index(to));
                        window.paint_quad(fill(Bounds::new(point(x0, top), size(x1 - x0, height)), color));
                    }
                }
            }
            origin = point(origin.x, origin.y + line_height);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{font, hsla};

    fn run(len: usize) -> TextRun {
        TextRun {
            len,
            font: font("JetBrains Mono"),
            color: hsla(0., 0., 0., 1.),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    #[test]
    fn lines_split_like_str_split() {
        let ranges: Vec<_> = lines("ab\n\ncde\n").collect();
        assert_eq!(ranges, [(0, 2), (3, 3), (4, 7), (8, 8)]);
        assert_eq!(lines("").collect::<Vec<_>>(), [(0, 0)]);
    }

    #[test]
    fn line_runs_slice_runs_spanning_newlines() {
        // "fn x\n  y" as runs of 3, 4 (spans the newline) and 1.
        let runs = [run(3), run(4), run(1)];
        let mut out = Vec::new();
        line_runs(&runs, 0, 4, &mut out);
        assert_eq!(out.iter().map(|r| r.len).collect::<Vec<_>>(), [3, 1]);
        line_runs(&runs, 5, 8, &mut out);
        assert_eq!(out.iter().map(|r| r.len).collect::<Vec<_>>(), [2, 1]);
    }

    #[test]
    fn baselines_follow_chromium_rounding() {
        // JetBrains Mono (ascent 1.02, descent 0.3 em) at 12/20: the web's baseline is 14 below the line top.
        let shift = web_baseline_shift(px(12.24), px(3.6), px(20.));
        assert!((f32::from(shift) + 0.32).abs() < 1e-4, "{shift:?}");
        // Inter (0.96875, 0.2412 em) at 13/18: the web's is 14, GPUI's 13.729.
        let shift = web_baseline_shift(px(12.59375), px(3.1357), px(18.));
        assert!((f32::from(shift) - 0.271).abs() < 1e-3, "{shift:?}");
    }

    #[test]
    fn generations_keep_used_entries() {
        let mut cache = Generations::<u32>::default();
        cache.insert(1, 10);
        for i in 0..GENERATION as u64 {
            cache.insert(100 + i, 0);
        }
        // Entry 1 aged into the older generation; a hit moves it back.
        assert_eq!(cache.find(1, |v| *v == 10), Some(&10));
        for i in 0..GENERATION as u64 {
            cache.insert(10_000 + i, 0);
        }
        assert_eq!(cache.find(1, |v| *v == 10), Some(&10));
        for i in 0..2 * GENERATION as u64 {
            cache.insert(20_000 + i, 0);
        }
        assert_eq!(cache.find(1, |v| *v == 10), None);
    }
}
