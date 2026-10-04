//! Scene `hello`: one Card with a Tag, the smoke test for theme, depth, Surface and text.
//!
//! The Card and Tag here are hand-assembled from tokens; the components slice replaces them with `horizon`'s Card
//! and Tag. The page scrolls (scroll room below the card) so `measure hello` has a cheap scroll to time.

use gpui::{
    AnyView, App, AppContext, Context, FontWeight, IntoElement, ParentElement, Render, Styled, Window, div,
    prelude::*, px,
};
use horizon::{ActiveTheme, surface};

pub fn build(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Hello).into()
}

struct Hello;

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.color;
        let text = &theme.text;

        let tag = div()
            .flex()
            .items_center()
            .flex_none()
            .h(px(22.))
            .px(px(10.))
            .rounded(px(11.))
            .bg(c.hover_2)
            .text_color(c.fg_muted)
            .text_size(px(text.sm.size))
            .line_height(px(text.sm.line_height))
            .child("Design system");

        let card = surface(theme.depth.elevation[1].clone(), theme.radius.card)
            .w(px(360.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(text.md.size))
                            .line_height(px(text.md.line_height))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.fg)
                            .child("Hello, GPUI"),
                    )
                    .child(
                        div()
                            .text_size(px(text.sm.size))
                            .line_height(px(text.sm.line_height))
                            .text_color(c.fg_muted)
                            .child("HorizonUI tokens, depth and Inter, painted natively."),
                    ),
            )
            .child(div().flex().child(tag));

        div()
            .id("hello-page")
            .size_full()
            .overflow_y_scroll()
            .child(div().p(px(48.)).child(card))
            // Scroll room for `measure`: its wheel script travels 1,800 px down and back.
            .child(div().h(px(2400.)))
    }
}
