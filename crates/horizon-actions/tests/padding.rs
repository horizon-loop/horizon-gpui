//! Padding rules (skills/horizon-gpui/references/padding.md) on painted toolbars: the tray pads every side the same,
//! its edge is never tighter than the gap between keys, and the keys follow its corners.

use gpui::{
    AnyElement, AppContext, Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_actions::prelude::*;
use horizon_core::audit::{PaddingRule, Shape, assert_padding};
use horizon_core::components::IconName;
use horizon_core::{ThemeName, ThemeOptions, infra};

struct Host {
    build: Box<dyn Fn() -> AnyElement>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(24.)).child((self.build)())
    }
}

fn paint(cx: &mut TestAppContext, theme: ThemeName, build: impl Fn() -> AnyElement + 'static) -> VisualTestContext {
    cx.update(|cx| infra::init(ThemeOptions::new(theme), cx));
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(1000.), px(300.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let host = cx.new(|_| Host { build: Box::new(build) });
            infra::window_root(host.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("`{selector}` is not painted"))
}

/// Round keys and pill trays: any radius past half the box is a pill once GPUI clamps it.
const PILL: f32 = 1000.;

fn tools(size: KeySize) -> AnyElement {
    Toolbar::new("tools")
        .size(size)
        .child(Key::new("select", IconName::Pointer).label("Select"))
        .child(Key::new("text", IconName::Type).label("Text").default_pressed(true))
        .child(Key::new("draw", IconName::PenLine).label("Draw"))
        .child(ToolbarSeparator::new())
        .child(Key::new("zoom", IconName::ZoomIn).label("Zoom in"))
        .into_any_element()
}

fn audit_tools(cx: &mut VisualTestContext) {
    let tray = Shape::new(bounds(cx, "hz-tray"), PILL);
    let keys: Vec<_> = ["hz-key:select", "hz-key:text", "hz-key:draw", "hz-key:zoom"]
        .into_iter()
        .map(|selector| Shape::new(bounds(cx, selector), PILL))
        .collect();
    assert_padding("Toolbar", tray, &keys, PaddingRule::uniform());
}

#[gpui::test]
fn toolbar_md_pads_evenly_and_keeps_keys_concentric(cx: &mut TestAppContext) {
    for theme in [ThemeName::Light, ThemeName::Dark] {
        let mut cx = paint(cx, theme, || tools(KeySize::Md));
        audit_tools(&mut cx);
    }
}

#[gpui::test]
fn toolbar_sm_pads_evenly_and_keeps_keys_concentric(cx: &mut TestAppContext) {
    let mut cx = paint(cx, ThemeName::Light, || tools(KeySize::Sm));
    audit_tools(&mut cx);
}
