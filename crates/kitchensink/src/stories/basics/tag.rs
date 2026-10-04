//! Web preview stories `Tag/*` (`horizon-ui/.design-sync/previews/Tag.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;

/// Web: `display: flex; flex-wrap: wrap; align-items: center; gap: 8; padding: 16`.
fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.)).p(px(16.))
}

pub const PLAIN: Story = Story {
    component: "Tag",
    story: "Plain",
    width: 322.,
    height: 54.,
    build: |_, _| element_fn(|_, _| row().children(["frontend", "billing", "infra", "needs-review"].map(Tag::new))),
};

const CATEGORY_LABELS: [&str; 8] = ["payments", "ledger", "auth", "reports", "webhooks", "web-console", "data", "docs"];

pub const CATEGORIES: Story = Story {
    component: "Tag",
    story: "Categories",
    width: 671.,
    height: 54.,
    build: |_, _| {
        element_fn(|_, _| {
            row().children(CATEGORY_LABELS.into_iter().zip(CatColor::ALL).map(|(label, cat)| Tag::new(label).cat(cat)))
        })
    },
};

pub const REMOVABLE: Story = Story {
    component: "Tag",
    story: "Removable",
    width: 506.,
    height: 54.,
    build: |_, _| {
        element_fn(|_, _| {
            let tag = |label: &'static str| Tag::new(label).on_remove(|_, _, _| {});
            row()
                .child(tag("infra"))
                .child(tag("billing-api").cat(CatColor::Cat4))
                .child(tag("owner: Ada Lovelace").cat(CatColor::Cat2))
                .child(tag("status: failing").cat(CatColor::Cat6))
        })
    },
};

pub const WITH_ICONS: Story = Story {
    component: "Tag",
    story: "WithIcons",
    width: 425.,
    height: 54.,
    build: |_, _| {
        element_fn(|_, _| {
            row()
                .child(Tag::new("release/2.4").icon(IconName::GitBranch))
                .child(Tag::new("Apollo").icon(IconName::Bot))
                .child(Tag::new("InvoiceService.kt").icon(IconName::FileCode))
                .child(Tag::new("tests").icon(IconName::Test))
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Tag",
    story: "DarkTheme",
    width: 525.,
    height: 54.,
    build: |_, _| {
        element_fn(|_, cx| {
            row()
                .bg(cx.theme().color.canvas)
                .child(Tag::new("frontend"))
                .child(Tag::new("payments").cat(CatColor::Cat1))
                .child(Tag::new("billing-api").cat(CatColor::Cat4).on_remove(|_, _, _| {}))
                .child(Tag::new("release/2.4").icon(IconName::GitBranch))
                .child(Tag::new("web-console").cat(CatColor::Cat6))
        })
    },
};
