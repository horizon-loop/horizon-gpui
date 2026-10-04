//! Scene `stress`: 5,000 plain rows in one scroll container, no list virtualization and no view caching, so every
//! scroll frame lays out and paints all of them. It exists to prove `measure` moves: its numbers must be clearly
//! worse than `hello`'s.

use gpui::{AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*, px};
use horizon_core::ActiveTheme;

const ROWS: usize = 5_000;

pub fn build(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Stress).into()
}

struct Stress;

impl Render for Stress {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = &cx.theme().color;
        div()
            .id("stress")
            .size_full()
            .overflow_y_scroll()
            .children((0..ROWS).map(|i| {
                div()
                    .flex()
                    .items_center()
                    .h(px(24.))
                    .px(px(12.))
                    .border_b_1()
                    .border_color(c.line_soft)
                    .bg(if i % 2 == 0 { c.surface } else { c.panel })
                    .child(format!("Row {i}"))
            }))
    }
}
