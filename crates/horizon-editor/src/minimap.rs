//! `Minimap` (web `shell/Minimap.tsx`; GPUIX `shell/Minimap.tsx`): a 64px overview of a file, one 2px row per line
//! (3px pitch) of token-coloured bars at 40%, with the visible range as a `hover`-filled rect under the bars.
//!
//! Web: `w-16 shrink-0 overflow-hidden p-2`; rows `mb-px flex h-0.5 overflow-hidden opacity-40`, each token's
//! non-blank body a bar of `0.8px` per character (its leading and trailing blanks as gaps); the viewport
//! `absolute inset-x-0 rounded-hz-chip bg-hz-hover` at `(from - 1) × 3`, `max(1, to - from + 1) × 3` tall.
//!
//! **Rendered once.** The web builds one element per token (a 10,000-line file is ~80,000 spans). Here the bars are
//! rasterized into image tiles of [`TILE_LINES`] lines at the window's scale (bar edges snapped to device pixels, as
//! Chrome snaps backgrounds), uploaded to GPUI's sprite atlas once and drawn as one sprite per visible tile. A frame
//! that only moves the viewport paints one quad and one or two sprites. Tiles are rasterized lazily (only those that
//! intersect the box) and kept in keyed element state; they are dropped from the atlas when the content, theme or
//! scale changes.
//!
//! The content key is `revision` when the owner passes one (the editor bumps it per edit), else a hash of the lines,
//! so a stateless `Minimap::new(id, lines)` re-rasterizes only when its text or colours change.
//!
//! The web minimap never scrolls (it shows the top of the file). With [`Minimap::scroll_fraction`] (the editor's
//! scroll position, 0..=1) a file taller than the box scrolls the overview so the viewport stays in view, as editors
//! do. The box fills its parent's height (it stretches in a flex row, as on the web).

use crate::line::CodeLine;
use gpui::{
    App, Bounds, ContentMask, Corners, ElementId, Entity, IntoElement, ParentElement, Pixels, Refineable, RenderImage,
    RenderOnce, StyleRefinement, Styled, Window, canvas, div, fill, point, prelude::*, px, size,
};
use horizon_core::{ActiveTheme, ThemeName};
use horizon_text::{SyntaxKind, syntax_color};
use std::hash::{Hash, Hasher};
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::sync::Arc;

/// `w-16`.
pub const MINIMAP_WIDTH: f32 = 64.;
/// `p-2`.
const PAD: f32 = 8.;
/// The bars' width: `w-16` minus the padding.
const INNER: f32 = MINIMAP_WIDTH - 2. * PAD;
/// Web `CHAR`: pixels per character.
const CHAR: f32 = 0.8;
/// Web `PITCH`: 2px bar plus 1px gap.
pub const PITCH: f32 = 3.;
const BAR: f32 = 2.;
/// Rows `opacity-40`.
const OPACITY: f32 = 0.4;
/// Lines per image tile: 1,536 CSS px, 3,072 device px at 2x (the Metal atlas takes textures up to 16,384).
pub const TILE_LINES: usize = 512;

#[derive(IntoElement)]
pub struct Minimap {
    id: ElementId,
    lines: Rc<Vec<CodeLine>>,
    viewport: Option<RangeInclusive<usize>>,
    scroll_fraction: Option<f32>,
    revision: Option<u64>,
    style: StyleRefinement,
}

impl Minimap {
    pub fn new(id: impl Into<ElementId>, lines: impl Into<Rc<Vec<CodeLine>>>) -> Self {
        Minimap {
            id: id.into(),
            lines: lines.into(),
            viewport: None,
            scroll_fraction: None,
            revision: None,
            style: StyleRefinement::default(),
        }
    }

    /// 1-based inclusive range of lines visible in the editor (web `viewport`).
    pub fn viewport(mut self, viewport: RangeInclusive<usize>) -> Self {
        self.viewport = Some(viewport);
        self
    }

    /// The editor's scroll position, 0 (top) to 1 (bottom): a file taller than the box scrolls the overview by
    /// this fraction of its overflow. Without it the overview shows the top of the file (the web).
    pub fn scroll_fraction(mut self, fraction: f32) -> Self {
        self.scroll_fraction = Some(fraction.clamp(0., 1.));
        self
    }

    /// The owner's content revision: tiles are re-rasterized when it changes (instead of hashing the lines each
    /// render). Bump it on every change of `lines`.
    pub fn revision(mut self, revision: u64) -> Self {
        self.revision = Some(revision);
        self
    }
}

impl Styled for Minimap {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Rasterized tiles for one content + theme + scale.
#[derive(Default)]
struct Tiles {
    key: u64,
    scale: f32,
    images: Vec<Option<Arc<RenderImage>>>,
}

fn content_key(lines: &Rc<Vec<CodeLine>>, revision: Option<u64>, theme: ThemeName) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    theme.hash(&mut hasher);
    match revision {
        Some(revision) => {
            (Rc::as_ptr(lines) as usize).hash(&mut hasher);
            revision.hash(&mut hasher);
        }
        None => {
            for line in lines.iter() {
                line.line.text.hash(&mut hasher);
                line.line.spans.hash(&mut hasher);
            }
        }
    }
    lines.len().hash(&mut hasher);
    hasher.finish()
}

impl RenderOnce for Minimap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Minimap { id, lines, viewport, scroll_fraction, revision, style } = self;
        let tiles: Entity<Tiles> = window.use_keyed_state(id.clone(), cx, |_, _| Tiles::default());
        let key = content_key(&lines, revision, cx.theme().name);
        let mut root = div().id(id).relative().flex_none().w(px(MINIMAP_WIDTH)).min_h_0().overflow_hidden();
        root.style().refine(&style);
        root.child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, cx| paint(bounds, &lines, viewport, scroll_fraction, key, &tiles, window, cx),
            )
            .absolute()
            .size_full(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn paint(
    bounds: Bounds<Pixels>,
    lines: &[CodeLine],
    viewport: Option<RangeInclusive<usize>>,
    scroll_fraction: Option<f32>,
    key: u64,
    tiles: &Entity<Tiles>,
    window: &mut Window,
    cx: &mut App,
) {
    let scale = window.scale_factor();
    let content_h = lines.len() as f32 * PITCH;
    let box_h = bounds.size.height / px(1.) - 2. * PAD;
    let offset = scroll_fraction.map_or(0., |f| (content_h - box_h).max(0.) * f);
    let origin = bounds.origin + point(px(PAD), px(PAD - offset));
    let theme = cx.theme();
    let (hover, radius) = (theme.color.hover, theme.radius.chip);

    // Content changed: drop the old tiles from the atlas.
    let stale = {
        let t = tiles.read(cx);
        t.key != key || t.scale != scale
    };
    if stale {
        let old = tiles.update(cx, |t, _| {
            t.key = key;
            t.scale = scale;
            std::mem::take(&mut t.images)
        });
        for image in old.into_iter().flatten() {
            window.drop_image(image).ok();
        }
    }

    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        if let Some(vp) = viewport {
            let (from, to) = (*vp.start(), *vp.end());
            let top = (from.max(1) - 1) as f32 * PITCH;
            let height = (to + 1).saturating_sub(from).max(1) as f32 * PITCH;
            window.paint_quad(
                fill(Bounds::new(origin + point(px(0.), px(top)), size(px(INNER), px(height))), hover)
                    .corner_radii(px(radius)),
            );
        }
        let count = lines.len().div_ceil(TILE_LINES);
        let first = ((offset / PITCH) as usize / TILE_LINES).min(count);
        let last = (((offset + box_h + 2. * PAD) / PITCH) as usize / TILE_LINES + 1).min(count);
        for ix in first..last {
            let image = tiles.read(cx).images.get(ix).cloned().flatten();
            let image = match image {
                Some(image) => image,
                None => {
                    let start = ix * TILE_LINES;
                    let end = (start + TILE_LINES).min(lines.len());
                    let image = Arc::new(rasterize(&lines[start..end], scale, cx));
                    tiles.update(cx, |t, _| {
                        if t.images.len() < count {
                            t.images.resize(count, None);
                        }
                        t.images[ix] = Some(image.clone());
                    });
                    image
                }
            };
            let tile_lines = (lines.len() - ix * TILE_LINES).min(TILE_LINES);
            let tile = Bounds::new(
                origin + point(px(0.), px(ix as f32 * TILE_LINES as f32 * PITCH)),
                size(px(INNER), px(tile_lines as f32 * PITCH)),
            );
            window.paint_image(bounds, tile, Corners::default(), image, 0, false).ok();
        }
    });
}

/// One tile: BGRA, straight alpha (GPUI's sprite format), `INNER × lines × PITCH` CSS px at `scale`.
fn rasterize(lines: &[CodeLine], scale: f32, cx: &App) -> RenderImage {
    let colors = &cx.theme().color;
    let width = (INNER * scale).round().max(1.) as u32;
    let height = ((lines.len() as f32 * PITCH * scale).round() as u32).max(1);
    let mut buffer = image::RgbaImage::new(width, height);
    let mut palette: [Option<[u8; 4]>; 13] = [None; 13];
    let mut bgra = |kind: SyntaxKind| {
        let ix = SyntaxKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        *palette[ix].get_or_insert_with(|| {
            let c = gpui::Rgba::from(syntax_color(kind, colors));
            let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
            [byte(c.b), byte(c.g), byte(c.r), byte(c.a * OPACITY)]
        })
    };
    let raw: &mut [u8] = &mut buffer;
    for (i, code) in lines.iter().enumerate() {
        let y0 = (i as f32 * PITCH * scale).round() as u32;
        let y1 = ((i as f32 * PITCH + BAR) * scale).round().min(height as f32) as u32;
        let mut col = 0usize;
        for (text, kind) in code.line.tokens() {
            // Web: `lead` blanks, the trimmed `body`, `trail` blanks, in UTF-16 units.
            let len: usize = text.encode_utf16().count();
            let trimmed = text.trim_start();
            let lead = len - trimmed.encode_utf16().count();
            let body = trimmed.trim_end().encode_utf16().count();
            if body > 0 {
                let x0 = ((col + lead) as f32 * CHAR * scale).round() as u32;
                let x1 = (((col + lead + body) as f32 * CHAR * scale).round() as u32).min(width);
                if x0 < x1 {
                    let px = bgra(kind);
                    for y in y0..y1 {
                        let row = (y * width) as usize * 4;
                        for x in x0..x1 {
                            raw[row + x as usize * 4..row + x as usize * 4 + 4].copy_from_slice(&px);
                        }
                    }
                }
            }
            col += len;
            if (col as f32 * CHAR * scale) >= width as f32 {
                break;
            }
        }
    }
    RenderImage::new(vec![image::Frame::new(buffer)])
}
