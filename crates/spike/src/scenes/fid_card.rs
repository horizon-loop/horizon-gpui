//! Scene `fid-card`: the web preview story `Card/Elevations` (`horizon-ui/.design-sync/previews/
//! Card.tsx`), for pixel comparison. Shoot at the web story size: 940 x 132 CSS px.

use gpui::{AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use horizon::prelude::*;

pub fn build(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Elevations).into()
}

struct Elevations;

impl Render for Elevations {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().color.fg_muted;
        // Web: `display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16; padding: 16`.
        div().flex().gap(px(16.)).p(px(16.)).children((0..3u8).map(|elevation| {
            Card::new(("elevation", elevation as usize))
                .flex_1()
                .min_w_0()
                .elevation(elevation)
                .title(format!("Elevation {elevation}"))
                .description(if elevation == 0 { "Hairline ring only" } else { "Soft shadow" })
                .child(Text::new("All 42 checks passed. Ready to deploy.").size(TextSize::Md).color(muted))
        }))
    }
}

/// Scene `fid-card-int`: web story `Card/Interactive` (rest, static hover look, disabled). 940 x 132 CSS px.
pub fn build_interactive(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Interactive).into()
}

struct Interactive;

impl Render for Interactive {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().color.fg_muted;
        let body = move || Text::new("All 42 checks passed. Ready to deploy.").size(TextSize::Md).color(muted);
        let card = |id: &'static str, title: &'static str, description: &'static str| {
            Card::new(id).flex_1().min_w_0().interactive(true).title(title).description(description).child(body())
        };
        div()
            .flex()
            .gap(px(16.))
            .p(px(16.))
            .child(card("billing", "billing-api", "Hover lifts one level"))
            .child(card("hovered", "Hovered", "Static hover look").state(CardState::Hover))
            .child(card("legacy", "legacy-api", "Archived, not focusable").disabled(true))
    }
}
