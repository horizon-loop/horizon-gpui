//! `Icon`: a monochrome lucide glyph tinted with one colour (port of GPUIX `foundations/Icon.tsx`).
//!
//! The SVGs in `lucide/` are lucide-static 1.51.0 (ISC, `lucide/LICENSE`) with `stroke-width="2"` rewritten to
//! HorizonUI's 1.6 (web `icons/Icon.tsx` draws every icon at `strokeWidth={1.6}`); nothing else is changed. They are
//! compiled into the binary and served by [`crate::Assets`], which the app registers with `with_assets`.
//!
//! An icon has no listeners, so it takes no hitbox and never eats its parent's click.

use gpui::{App, Hsla, IntoElement, Pixels, RenderOnce, Styled, Svg, Window, px, svg};

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        /// HorizonUI icon names (the web `Icons.*` names) and the lucide glyph each one draws.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum IconName { $($name,)* }

        impl IconName {
            pub const ALL: &'static [IconName] = &[$(IconName::$name,)*];

            /// Asset path served by [`crate::Assets`].
            pub fn path(self) -> &'static str {
                match self { $(IconName::$name => concat!("icons/", $file, ".svg"),)* }
            }

            /// The SVG source.
            pub fn svg(self) -> &'static [u8] {
                match self { $(IconName::$name => include_bytes!(concat!("lucide/", $file, ".svg")),)* }
            }
        }
    };
}

icons! {
    AlertCircle = "circle-alert",
    Calendar = "calendar",
    Check = "check",
    Circle = "circle",
    GitBranch = "git-branch",
    ListChecks = "list-checks",
    MoreHorizontal = "ellipsis",
    Paperclip = "paperclip",
    Plus = "plus",
    SignalHigh = "signal-high",
    SignalLow = "signal-low",
    SignalMedium = "signal-medium",
    Sparkles = "sparkles",
    // Web `Icons.Close`.
    X = "x",
}

#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: Pixels,
    color: Option<Hsla>,
}

impl Icon {
    /// 16px, tinted with the inherited text colour.
    pub fn new(name: IconName) -> Self {
        Icon { name, size: px(16.), color: None }
    }

    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into();
        self
    }

    /// Default: the inherited text colour (CSS `currentColor`), which is `fg` at the window root.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// The bare svg element for `name`: callers that need hover or group styles on the glyph itself (the Tag's remove
/// button) start from this.
pub fn icon_svg(name: IconName, size: Pixels) -> Svg {
    svg().path(name.path()).size(size).flex_none()
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        // A RenderOnce renders during its parent's layout, inside the parent's text style, so the cascaded text
        // colour is the parent's foreground. GPUI's svg paints with its own `text_color` only (gpui `svg.rs`), so
        // the inherited colour is resolved here.
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        icon_svg(self.name, self.size).text_color(color)
    }
}
