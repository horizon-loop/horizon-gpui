//! Web preview stories `Pagination/*` (`horizon-ui/.design-sync/previews/Pagination.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{App, Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_navigation::prelude::*;

/// Web `pad`: `padding: 16; flex column; gap: 12; align-items: flex-start`.
fn pad() -> Div {
    div().flex().flex_col().items_start().gap(px(12.)).p(px(16.))
}

/// Web `cap`: `text-hz-xs text-hz-fg-subtle`.
fn cap(text: &'static str, cx: &App) -> Text {
    Text::new(text).size(TextSize::Xs).color(cx.theme().color.fg_subtle)
}

/// The web demo pagination (`isDemo`): page 3 of 12.
fn demo(id: &'static str) -> Pagination {
    Pagination::new(id).default_page(3).page_count(12)
}

pub const DEFAULT: Story = Story {
    component: "Pagination",
    story: "Default",
    width: 331.,
    height: 62.,
    build: |_, _| element_fn(|_, _| pad().child(demo("pages"))),
};

pub const POSITIONS: Story = Story {
    component: "Pagination",
    story: "Positions",
    width: 343.,
    height: 224.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad()
                .child(cap("First page", cx))
                .child(Pagination::new("first").page(1).page_count(20))
                .child(cap("Middle", cx))
                .child(Pagination::new("middle").page(10).page_count(20))
                .child(cap("Last page", cx))
                .child(Pagination::new("last").page(20).page_count(20))
        })
    },
};

pub const FEW_PAGES: Story = Story {
    component: "Pagination",
    story: "FewPages",
    width: 232.,
    height: 62.,
    build: |_, _| element_fn(|_, _| pad().child(Pagination::new("pages").page(2).page_count(4))),
};

pub const WIDER_SIBLINGS: Story = Story {
    component: "Pagination",
    story: "WiderSiblings",
    width: 402.,
    height: 62.,
    build: |_, _| element_fn(|_, _| pad().child(Pagination::new("pages").page(10).page_count(40).siblings(2))),
};

pub const DARK_THEME: Story = Story {
    component: "Pagination",
    story: "DarkTheme",
    width: 331.,
    height: 104.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad()
                .bg(cx.theme().color.canvas)
                .child(demo("pages"))
                .child(Pagination::new("middle").page(10).page_count(20))
        })
    },
};
