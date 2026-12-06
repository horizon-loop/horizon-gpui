//! `EmptyState`: centred placeholder for a view with nothing to show (web `feedback/EmptyState.tsx`).
//!
//! Web: `flex flex-col items-center text-center`, sm `gap-2 px-4 py-6`, md `gap-3 px-6 py-12`; the icon in a 40px
//! `rounded-hz-card bg-hz-hover-2 text-hz-fg-muted` tile (svg 20); title `text-hz-md font-semibold`; description
//! `max-w-xs text-hz-base text-hz-fg-muted`; actions `mt-1 flex gap-2`. The web mounts with `hz-animate-slide-up`
//! (a one-shot 260 ms entrance); here it renders at rest (see the crate docs).

use horizon_core::sp;
use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, Refineable, RenderOnce, SharedString, StyleRefinement,
    Styled, Window, div, prelude::FluentBuilder, px,
};
use horizon_core::ActiveTheme;
use horizon_core::components::text::web_text;
use horizon_core::prelude::{Icon, IconName};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EmptyStateSize {
    Sm,
    #[default]
    Md,
}

#[derive(IntoElement)]
pub struct EmptyState {
    icon: Option<IconName>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    actions: Option<AnyElement>,
    size: EmptyStateSize,
    style: StyleRefinement,
}

impl Default for EmptyState {
    fn default() -> Self {
        Self::new()
    }
}

impl EmptyState {
    pub fn new() -> Self {
        EmptyState {
            icon: None,
            title: None,
            description: None,
            actions: None,
            size: EmptyStateSize::Md,
            style: StyleRefinement::default(),
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Buttons under the text, in a row with an 8px gap.
    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_any_element());
        self
    }

    pub fn size(mut self, size: EmptyStateSize) -> Self {
        self.size = size;
        self
    }
}

impl Styled for EmptyState {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.color;
        let (gap, pad_x, pad_y) = match self.size {
            EmptyStateSize::Sm => (8., 16., 24.),
            EmptyStateSize::Md => (12., 24., 48.),
        };
        let (md, base) = (theme.text.md, theme.text.base);
        let mut root = div().flex().flex_col().items_center().text_center().gap(sp(gap)).px(sp(pad_x)).py(sp(pad_y));
        root.style().refine(&self.style);
        root.when_some(self.icon, |this, icon| {
            this.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(sp(40.))
                    .rounded(px(theme.radius.card))
                    .bg(c.hover_2)
                    .child(Icon::new(icon).size(sp(20.)).color(c.fg_muted)),
            )
        })
        .when_some(self.title, |this, title| {
            this.child(
                div()
                    .text_size(px(md.size))
                    .line_height(px(md.line_height))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg)
                    .child(web_text(title)),
            )
        })
        .when_some(self.description, |this, description| {
            this.child(
                div()
                    .max_w(sp(320.))
                    .text_size(px(base.size))
                    .line_height(px(base.line_height))
                    .text_color(c.fg_muted)
                    .child(web_text(description)),
            )
        })
        .when_some(self.actions, |this, actions| {
            this.child(div().mt(sp(4.)).flex().items_center().gap(sp(8.)).child(actions))
        })
    }
}
