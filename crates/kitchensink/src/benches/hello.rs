//! Scene `hello`: one Card with a Tag, the smoke test for theme, depth, Surface, Text, Icon, Card and Tag.
//!
//! The page scrolls (scroll room below the card) so `measure hello` has a cheap scroll to time.

use gpui::{AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*, px};
use horizon_core::prelude::*;

pub fn build(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Hello).into()
}

struct Hello;

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let card = Card::new("hello-card")
            .w(px(360.))
            .title("Hello, GPUI")
            .description("HorizonUI tokens, depth and Inter, painted natively.")
            .footer("Started 4m ago by Apollo")
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(Tag::new("Design system"))
                    .child(Tag::new("payments").cat(CatColor::Cat1))
                    .child(Tag::new("release/2.4").icon(IconName::GitBranch)),
            );

        div()
            .id("hello-page")
            .size_full()
            .overflow_y_scroll()
            .child(div().p(px(48.)).child(card))
            // Scroll room for `measure`: its wheel script travels 1,800 px down and back.
            .child(div().h(px(2400.)))
    }
}
