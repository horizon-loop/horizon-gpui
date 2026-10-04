//! Web preview stories `Breadcrumbs/*` (`horizon-ui/.design-sync/previews/Breadcrumbs.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_navigation::prelude::*;
use super::fixtures;

/// Web `pad`: `padding: 16; flex column; gap: 12`.
fn pad() -> Div {
    div().flex().flex_col().items_start().gap(px(12.)).p(px(16.))
}


fn crumbs(id: &'static str) -> Breadcrumbs {
    Breadcrumbs::new(id).items(fixtures::breadcrumb_items())
}

pub const DEFAULT: Story = Story {
    component: "Breadcrumbs",
    story: "Default",
    width: 413.,
    height: 58.,
    build: |_, _| element_fn(|_, _| pad().child(crumbs("path"))),
};

pub const ALL_ITEMS: Story = Story {
    component: "Breadcrumbs",
    story: "AllItems",
    width: 477.,
    height: 56.,
    build: |_, _| element_fn(|_, _| pad().child(crumbs("path").max_items(10))),
};

pub const OVERFLOW_MENU_OPEN: Story = Story {
    component: "Breadcrumbs",
    story: "OverflowMenuOpen",
    width: 350.,
    height: 232.,
    build: |_, _| element_fn(|_, _| pad().pb(px(190.)).child(crumbs("path").max_items(3).default_overflow_open(true))),
};

pub const SIZES: Story = Story {
    component: "Breadcrumbs",
    story: "Sizes",
    width: 477.,
    height: 92.,
    build: |_, _| {
        element_fn(|_, _| {
            pad()
                .child(crumbs("md").max_items(10).size(BreadcrumbsSize::Md))
                .child(crumbs("sm").max_items(10).size(BreadcrumbsSize::Sm))
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Breadcrumbs",
    story: "DarkTheme",
    width: 454.,
    height: 94.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad()
                .bg(cx.theme().color.canvas)
                .child(crumbs("path"))
                .child(crumbs("sm").max_items(10).size(BreadcrumbsSize::Sm))
        })
    },
};
