//! `Tag`: neutral label chip with an optional categorical dot, icon and remove button (web
//! `components/data/Tag.tsx`, GPUIX `data/Tag.tsx`).
//!
//! Web: `inline-flex h-5.5 items-center gap-1 rounded-full bg-hz-hover-2 px-2.5 text-hz-sm text-hz-fg-muted`, icons
//! 12px, dot `size-1.5`, remove button `size-3.5 -mr-0.5 rounded-full text-hz-fg-subtle hover:text-hz-fg` with a 12px
//! close glyph.

use crate::sp;
use crate::components::icon::{Icon, IconName};
use crate::components::text::exact_line;
use crate::theme::ActiveTheme;
use gpui::{
    App, ClickEvent, ElementId, FocusHandle, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, div, prelude::*, px,
};

/// Categorical colours (web `cat-1..8`), shared by Tag, ResourceChip and Avatar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CatColor {
    Cat1,
    Cat2,
    Cat3,
    Cat4,
    Cat5,
    Cat6,
    Cat7,
    Cat8,
}

impl CatColor {
    pub const ALL: [CatColor; 8] =
        [Self::Cat1, Self::Cat2, Self::Cat3, Self::Cat4, Self::Cat5, Self::Cat6, Self::Cat7, Self::Cat8];

    /// The theme colour (`cat-N`).
    pub fn color(self, cx: &App) -> Hsla {
        let c = &cx.theme().color;
        match self {
            Self::Cat1 => c.cat_1,
            Self::Cat2 => c.cat_2,
            Self::Cat3 => c.cat_3,
            Self::Cat4 => c.cat_4,
            Self::Cat5 => c.cat_5,
            Self::Cat6 => c.cat_6,
            Self::Cat7 => c.cat_7,
            Self::Cat8 => c.cat_8,
        }
    }
}

type RemoveHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Tag {
    label: SharedString,
    id: Option<ElementId>,
    cat: Option<CatColor>,
    icon: Option<IconName>,
    on_remove: Option<RemoveHandler>,
}

impl Tag {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Tag { label: label.into(), id: None, cat: None, icon: None, on_remove: None }
    }

    /// Leading categorical dot.
    pub fn cat(mut self, cat: CatColor) -> Self {
        self.cat = Some(cat);
        self
    }

    /// 12px icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows the remove button (click, or Enter/Space when focused).
    pub fn on_remove(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Box::new(handler));
        self
    }

    /// Element id of the remove button. Default: the label, which is unique among the tags of one row; set this when
    /// two removable tags with the same label share a parent.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl RenderOnce for Tag {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Tag { label, id, cat, icon, on_remove } = self;
        let theme = cx.theme();
        let c = &theme.color;
        let (fg, fg_muted, fg_subtle, focus_ring, hover_2) = (c.fg, c.fg_muted, c.fg_subtle, c.focus_ring, c.hover_2);
        let sm = theme.text.sm;
        let dot = cat.map(|cat| div().size(sp(6.)).flex_none().rounded_full().bg(cat.color(cx)));

        let removable = on_remove.is_some();
        let remove = on_remove.map(|handler| {
            let id = id.unwrap_or_else(|| ElementId::Name(label.clone()));
            let focus: FocusHandle =
                window.use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true)).read(cx).clone();
            let focus_visible = focus.is_focused(window) && window.last_input_was_keyboard();
            div()
                .id(id)
                .track_focus(&focus)
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(sp(14.))
                .rounded_full()
                .text_color(fg_subtle)
                // The glyph takes the button's text colour when it renders inside the button's layout, hover included.
                .hover(move |style| style.text_color(fg))
                .on_click(handler)
                .child(Icon::new(IconName::Close).size(sp(12.)))
                .when(focus_visible, |this| {
                    // Web `hz-focus-ring`: 2px outline, offset 1px.
                    this.child(
                        div()
                            .absolute()
                            .top(px(-3.))
                            .bottom(px(-3.))
                            .left(px(-3.))
                            .right(px(-3.))
                            .rounded_full()
                            .border_2()
                            .border_color(focus_ring),
                    )
                })
        });

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(4.))
            .h(sp(22.))
            .pl(sp(10.))
            // Web: `px-2.5` and `-mr-0.5` on the remove button. A negative margin on the last flex child collapses
            // the chip's measured width in GPUI 0.3.7 (the chip shrank to ~16px), so the 2px come off the padding.
            .pr(sp(if removable { 8. } else { 10. }))
            .rounded_full()
            .bg(hover_2)
            .whitespace_nowrap()
            .text_size(px(sm.size))
            .line_height(px(sm.line_height))
            .text_color(fg_muted)
            .children(dot)
            .children(icon.map(|icon| Icon::new(icon).size(sp(12.))))
            .child(exact_line(label, sm.size, window))
            .children(remove)
    }
}
