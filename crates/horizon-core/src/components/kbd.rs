//! `Kbd`: a keyboard shortcut as keycaps (web `foundations/Kbd.tsx`).
//!
//! Web: keys in an `inline-flex gap-0.5` row; each key `bg-hz-key shadow-hz-key`, `text-hz-xs font-hz-mono
//! text-hz-fg-muted`, `rounded-hz-chip`, small `h-[18px] min-w-[18px] px-1`, medium `h-[26px] min-w-[26px] px-1.5`.
//! Each key is one [`Surface`] on the `key` recipe (its whole CSS shadow stack on one element).

use crate::sp;
use crate::components::text::exact_line_with;
use crate::surface::Surface;
use crate::theme::ActiveTheme;
use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};
use smallvec::SmallVec;

/// Keycap size (web `sm | md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KbdSize {
    #[default]
    Sm,
    Md,
}

#[derive(IntoElement)]
pub struct Kbd {
    keys: SmallVec<[SharedString; 3]>,
    size: KbdSize,
}

impl Kbd {
    /// `keys` in order, one keycap each: `Kbd::new(["⌘", "K"])`.
    pub fn new<K: Into<SharedString>>(keys: impl IntoIterator<Item = K>) -> Self {
        Kbd { keys: keys.into_iter().map(Into::into).collect(), size: KbdSize::Sm }
    }

    pub fn size(mut self, size: KbdSize) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for Kbd {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let xs = theme.text.xs;
        let (height, pad) = match self.size {
            KbdSize::Sm => (18., 4.),
            KbdSize::Md => (26., 6.),
        };
        let radius = theme.radius.chip;
        let key = &theme.depth.key;
        let row = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(2.))
            .font_family(theme.font.mono.clone())
            .text_size(px(xs.size))
            .line_height(px(xs.line_height))
            .text_color(theme.color.fg_muted);
        let mono = theme.font.mono.clone();
        row.children(self.keys.into_iter().map(|label| {
            let text = exact_line_with(label, xs.size, Some(mono.clone()), None, window);
            Surface::on(div(), key.clone(), radius)
                .height(height)
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(height))
                .px(sp(pad))
                .child(text)
        }))
    }
}
