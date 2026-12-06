//! Small foundations (web `components/foundations/`): [`Divider`], [`Groove`], [`Tray`], [`Highlight`] and the
//! [`stack`] / [`inline`] layout helpers.

use crate::sp;
use crate::components::text::web_text;
use crate::surface::Surface;
use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, App, Bounds, Div, FontWeight, HighlightStyle, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels, Refineable,
    RenderOnce, SharedString, StyleRefinement, Styled, StyledText, UnderlineStyle, Window, canvas, div, fill, point,
    px, size,
};
use smallvec::SmallVec;
use std::ops::Range;

/// Web `Stack`: a column with a gap of `gap` Tailwind steps (4px each; the web scale is 0, 1, 2, 3, 4, 6, 8),
/// children stretched across (web `align="stretch"`). Chain native styles for the rest (`.items_start()`, ..).
/// A plain `Div`: no component wrapper, no cost.
pub fn stack(gap: u8) -> Div {
    div().flex().flex_col().gap(sp(gap as f32 * 4.))
}

/// Web `Inline`: a row with a gap of `gap` Tailwind steps, children centred across (web `align="center"`). Chain
/// `.justify_between()`, `.flex_wrap()`, `.items_start()` as needed.
pub fn inline(gap: u8) -> Div {
    div().flex().flex_row().items_center().gap(sp(gap as f32 * 4.))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

/// 1px hairline (web `Divider`): horizontal (solid or dashed), vertical, or split around a label.
#[derive(IntoElement)]
pub struct Divider {
    orientation: Orientation,
    dashed: bool,
    label: Option<SharedString>,
}

impl Divider {
    pub fn horizontal() -> Self {
        Divider { orientation: Orientation::Horizontal, dashed: false, label: None }
    }

    /// A vertical hairline stretching to the row's height.
    pub fn vertical() -> Self {
        Divider { orientation: Orientation::Vertical, dashed: false, label: None }
    }

    /// Dashed `line-strong` (plain horizontal dividers only).
    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }

    /// Splits the line around `label` (web: `text-hz-xs text-hz-fg-subtle uppercase`).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.color;
        if self.orientation == Orientation::Vertical {
            return div().w(px(1.)).self_stretch().flex_none().bg(c.line);
        }
        match self.label {
            Some(label) => {
                let xs = theme.text.xs;
                let line = || div().h(px(1.)).flex_1().bg(c.line);
                // Web `tracking-wide` (0.025em after each glyph): GPUI has no letter-spacing, so the label box takes
                // the tracked width (the lines end where the web's do) and the untracked run is centred in it.
                let label = SharedString::from(label.to_uppercase());
                let run = window.text_style().to_run(label.len());
                let shaped = window.text_system().shape_line(label.clone(), px(xs.size), &[run], None).width;
                let width = shaped + px(label.chars().count() as f32 * 0.025 * xs.size);
                div()
                    .flex()
                    .items_center()
                    .gap(sp(12.))
                    .child(line())
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .justify_center()
                            .w(width)
                            .whitespace_nowrap()
                            .text_size(px(xs.size))
                            .line_height(px(xs.line_height))
                            .text_color(c.fg_subtle)
                            .child(web_text(label)),
                    )
                    .child(line())
            }
            None if self.dashed => {
                let color = c.line_strong;
                let dashes = canvas(|_, _, _| (), move |bounds, _, window, _| paint_dashes(bounds, color, window));
                div().h(px(1.)).w_full().flex_none().child(dashes.size_full())
            }
            None => div().h(px(1.)).w_full().flex_none().bg(c.line),
        }
    }
}

/// A 1px dashed line as Chrome draws `border-top: 1px dashed`: 3px dashes, the gaps (about 2px) stretched so the line
/// starts and ends with a dash. GPUI's own dashed border uses 2px dashes and 1px gaps (gpui-pre-apple
/// `shaders.metal:229-231`), so the dashes are quads painted by one canvas element.
fn paint_dashes(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    const DASH: f32 = 3.;
    let len = f32::from(bounds.size.width);
    let dash = DASH.min(len);
    let count = ((len + 2.) / (DASH + 2.)).round().max(1.);
    let gap = if count > 1. { (len - dash * count) / (count - 1.) } else { 0. };
    for i in 0..count as usize {
        let origin = point(bounds.origin.x + px(i as f32 * (dash + gap)), bounds.origin.y);
        window.paint_quad(fill(Bounds::new(origin, size(px(dash), px(1.))), color));
    }
}

/// Separator between groups inside a Tray (web `Groove`): one `depth.groove` line, 1px. Vertical 1 x 18px (half a
/// 40px key, so it never reaches the tray's lit edge), horizontal full width x 1px.
#[derive(IntoElement)]
pub struct Groove {
    orientation: Orientation,
}

impl Groove {
    pub fn vertical() -> Self {
        Groove { orientation: Orientation::Vertical }
    }

    pub fn horizontal() -> Self {
        Groove { orientation: Orientation::Horizontal }
    }
}

impl RenderOnce for Groove {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let line = cx.theme().depth.groove;
        match self.orientation {
            Orientation::Vertical => div().flex_none().w(px(1.)).h(sp(18.)).rounded_full().bg(line),
            Orientation::Horizontal => div().flex_none().w_full().h(px(1.)).bg(line),
        }
    }
}

/// Tray padding (web `sm | md` = 6 / 8 px).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TrayPadding {
    Sm,
    #[default]
    Md,
}

/// Tray corners (`Key` = `card` 12px, `Tray` = `tray` 16px, `Full` = a pill: half the tray's height, for one-row
/// toolbars of round keys, which are then concentric by construction).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TrayRadius {
    Key,
    #[default]
    Tray,
    Full,
}

/// Raised tactile container for toolbars, action bars and palettes (web `Tray`): `hz-tray inline-flex items-center
/// gap-2`, one [`Surface`] on the `tray` recipe.
#[derive(IntoElement)]
pub struct Tray {
    padding: TrayPadding,
    radius: TrayRadius,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 8]>,
}

impl Tray {
    pub fn new() -> Self {
        Tray {
            padding: TrayPadding::Md,
            radius: TrayRadius::Tray,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    pub fn padding(mut self, padding: TrayPadding) -> Self {
        self.padding = padding;
        self
    }

    pub fn radius(mut self, radius: TrayRadius) -> Self {
        self.radius = radius;
        self
    }
}

impl Default for Tray {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Tray {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Tray {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Tray {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let radius = match self.radius {
            TrayRadius::Key => theme.radius.card,
            TrayRadius::Tray => theme.radius.tray,
            // GPUI clamps every quad's and shadow's radii to half its shorter side (gpui `style.rs:709`).
            TrayRadius::Full => PILL,
        };
        let pad = match self.padding {
            TrayPadding::Sm => sp(6.),
            // web `p-hz-tray-pad`: 8 regular, 4 small, 8 large (tray radius = key radius + padding).
            TrayPadding::Md => px(theme.inset.tray_pad),
        };
        // `hz-tray`: the padding audit's handle on the painted box (test builds only; a no-op in release).
        let mut base =
            div().debug_selector(|| "hz-tray".into()).flex().flex_none().items_center().gap(sp(8.)).p(pad);
        base.style().refine(&self.style);
        Surface::on(base, theme.depth.tray.clone(), radius).children(self.children)
    }
}

/// A radius larger than any control: GPUI clamps it to half the box's shorter side, which makes a pill.
const PILL: f32 = 1000.;

/// Text with match ranges emphasised (web `Highlight`, used by CommandPalette and SettingsLayout): semibold with a
/// 2px `success` underline. `ranges` are byte ranges on char boundaries. One shaped text run set, no extra elements.
/// GPUI places the underline itself (no `underline-offset`).
#[derive(IntoElement)]
pub struct Highlight {
    text: SharedString,
    ranges: SmallVec<[Range<usize>; 4]>,
}

impl Highlight {
    pub fn new(text: impl Into<SharedString>, ranges: impl IntoIterator<Item = Range<usize>>) -> Self {
        Highlight { text: text.into(), ranges: ranges.into_iter().collect() }
    }
}

impl RenderOnce for Highlight {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            underline: Some(UnderlineStyle { thickness: px(2.), color: Some(cx.theme().color.success), wavy: false }),
            ..Default::default()
        };
        web_text(StyledText::new(self.text).with_highlights(self.ranges.into_iter().map(move |range| (range, style))))
    }
}
