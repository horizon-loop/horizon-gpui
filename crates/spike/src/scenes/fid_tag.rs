//! Scenes `fid-tag` and `fid-tag-cat`: the web preview stories `Tag/Plain` and `Tag/Categories`
//! (`horizon-ui/.design-sync/previews/Tag.tsx`), for pixel comparison. Shoot at the web story sizes:
//! 322 x 54 and 671 x 54 CSS px.

use gpui::{AnyView, App, AppContext, Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px};
use horizon::prelude::*;

pub fn build(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Plain).into()
}

pub fn build_categories(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Categories).into()
}

/// Web: `display: flex; flex-wrap: wrap; align-items: center; gap: 8; padding: 16`.
fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.)).p(px(16.))
}

struct Plain;

impl Render for Plain {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        row().children(["frontend", "billing", "infra", "needs-review"].map(Tag::new))
    }
}

struct Categories;

const CATEGORIES: [&str; 8] = ["payments", "ledger", "auth", "reports", "webhooks", "web-console", "data", "docs"];

impl Render for Categories {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        row().children(CATEGORIES.into_iter().zip(CatColor::ALL).map(|(label, cat)| Tag::new(label).cat(cat)))
    }
}

/// Scene `fid-tag-rm`: web story `Tag/Removable`. 506 x 54 CSS px.
pub fn build_removable(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Removable).into()
}

struct Removable;

impl Render for Removable {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let tag = |label: &'static str| Tag::new(label).on_remove(|_, _, _| {});
        row()
            .child(tag("infra"))
            .child(tag("billing-api").cat(CatColor::Cat4))
            .child(tag("owner: Ada Lovelace").cat(CatColor::Cat2))
            .child(tag("status: failing").cat(CatColor::Cat6))
    }
}
