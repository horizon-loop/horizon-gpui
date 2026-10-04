//! TokenUsage behaviour on GPUI's test platform: the budget bar shows only for a positive budget, the trend only
//! for two or more points, and the card stays within `max-w-sm` (384px).

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_chat::prelude::*;
use horizon_core::{ThemeName, ThemeOptions, infra};

type RenderFn = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

struct Host {
    render: RenderFn,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(20.)).child((self.render)(window, cx))
    }
}

fn setup(cx: &mut TestAppContext, render: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> VisualTestContext {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light).reduced_motion(true), cx));
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(600.), px(500.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let host = cx.new(|_| Host { render: Box::new(render) });
            infra::window_root(host.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx
}

const HISTORY: [f32; 4] = [820., 940., 760., 1100.];

#[gpui::test]
fn budget_and_trend_show_with_their_data(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| {
        TokenUsage::new("usage").cost(42.5).budget(50.).history(HISTORY).input(4_800_000).into_any_element()
    });
    let budget = cx.debug_bounds("hz-token-usage-budget").expect("a positive budget draws the bar");
    let trend = cx.debug_bounds("hz-token-usage-trend").expect("two or more points draw the trend");
    assert!(trend.top() > budget.bottom(), "the trend sits under the budget bar and the totals");
    assert_eq!(trend.size.height, px(36.));
    assert_eq!(trend.size.width, px(384. - 32.), "the trend fills the 384px card inside its 16px padding");
}

#[gpui::test]
fn zero_budget_and_one_point_hide_bar_and_trend(cx: &mut TestAppContext) {
    let mut cx =
        setup(cx, |_, _| TokenUsage::new("usage").cost(7.86).currency("EUR").budget(0.).history([410.]).into_any_element());
    assert!(cx.debug_bounds("hz-token-usage-budget").is_none(), "budget 0 hides the bar");
    assert!(cx.debug_bounds("hz-token-usage-trend").is_none(), "one point is no trend");
}

#[gpui::test]
fn unset_budget_hides_the_bar(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| TokenUsage::new("usage").cost(7.86).into_any_element());
    assert!(cx.debug_bounds("hz-token-usage-budget").is_none());
}
