//! Padding rules (skills/horizon-gpui/references/padding.md) on painted action containers: toolbar trays and segmented
//! tracks pad every side the same, their edge is never tighter than the gap between items, and the items follow their
//! corners; button groups and split buttons keep one pill silhouette, and every label sits centred in its button.

use gpui::{
    AnyElement, AppContext, Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_actions::prelude::*;
use horizon_core::audit::{PaddingRule, Shape, assert_padding};
use horizon_core::components::{Button, IconName};
use horizon_core::Size;
use horizon_core::{ThemeName, ThemeOptions, infra};

struct Host {
    build: Box<dyn Fn() -> AnyElement>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Start-aligned column: containers keep their own width instead of stretching across the window.
        div().size_full().p(px(24.)).flex().flex_col().items_start().child((self.build)())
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

/// (value, item selector, label selector).
const SEGMENTS: [(&str, &str, &str); 3] = [
    ("code", "hz-segmented-item:code", "hz-segmented-label:code"),
    ("split", "hz-segmented-item:split", "hz-segmented-label:split"),
    ("preview", "hz-segmented-item:preview", "hz-segmented-label:preview"),
];

fn segmented(size: Size) -> AnyElement {
    SegmentedControl::new("view", SEGMENTS.map(|(value, ..)| SegmentedOption::new(value, value.to_uppercase())))
        .size(size)
        .into_any_element()
}

/// Track `p-[3px]` (web) around pill items: uniform, and each item's half height = track radius − 3.
#[gpui::test]
fn segmented_track_pads_evenly_and_items_follow_its_corners(cx: &mut TestAppContext) {
    for size in [Size::Sm, Size::Md, Size::Lg] {
        let mut cx = paint(cx, ThemeName::Light, move || segmented(size));
        let track = Shape::new(bounds(&mut cx, "hz-segmented"), PILL);
        let items: Vec<_> = SEGMENTS.iter().map(|&(_, item, _)| Shape::new(bounds(&mut cx, item), PILL)).collect();
        assert_padding(&format!("SegmentedControl {size:?}"), track, &items, PaddingRule::uniform());
        for (&(value, _, label), item) in SEGMENTS.iter().zip(items) {
            let label = Shape::new(bounds(&mut cx, label), 0.);
            assert_padding(&format!("SegmentedControl {size:?} item `{value}`"), item, &[label], PaddingRule::control());
        }
    }
}

/// (id, button selector, label selector).
const DAYS: [(&str, &str, &str); 3] = [
    ("day", "hz-button:day", "hz-button-label:day"),
    ("week", "hz-button:week", "hz-button-label:week"),
    ("month", "hz-button:month", "hz-button-label:month"),
];

fn days(attached: bool, size: Size) -> AnyElement {
    ButtonGroup::new("range")
        .attached(attached)
        .size(size)
        .children(DAYS.map(|(id, ..)| Button::new(id, id.to_uppercase())))
        .into_any_element()
}

/// An attached group is one pill: no inset, no gap, the end buttons carry its rounded ends.
#[gpui::test]
fn attached_button_group_is_one_pill(cx: &mut TestAppContext) {
    for size in [Size::Sm, Size::Md, Size::Lg] {
        let mut cx = paint(cx, ThemeName::Light, move || days(true, size));
        let group = Shape::new(bounds(&mut cx, "hz-button-group"), PILL);
        let last = DAYS.len() - 1;
        let buttons: Vec<_> = DAYS
            .iter()
            .enumerate()
            .map(|(at, &(_, button, _))| {
                // The outer corners are pills, the inner ones square.
                let radius = if at == 0 || at == last { PILL } else { 0. };
                Shape::new(bounds(&mut cx, button), radius)
            })
            .collect();
        assert_padding(&format!("ButtonGroup attached {size:?}"), group, &buttons, PaddingRule::uniform());
    }
}

/// Every label is centred between its button's hairlines. In an attached group the next button's ring covers a
/// button's last pixel (the shared hairline), so its visible face ends 1px before its box.
#[gpui::test]
fn button_group_labels_are_centred(cx: &mut TestAppContext) {
    for attached in [false, true] {
        for size in [Size::Sm, Size::Md, Size::Lg] {
            let mut cx = paint(cx, ThemeName::Light, move || days(attached, size));
            for (at, &(id, button, label)) in DAYS.iter().enumerate() {
                let mut face = bounds(&mut cx, button);
                if attached && at < DAYS.len() - 1 {
                    face.size.width -= px(1.);
                }
                let label = Shape::new(bounds(&mut cx, label), 0.);
                let name = format!("ButtonGroup attached={attached} {size:?} `{id}`");
                assert_padding(&name, Shape::new(face, PILL), &[label], PaddingRule::control());
            }
        }
    }
}

/// Main half, 1px divider and the 24px chevron make one pill with no inset and no gap; the main label is centred.
#[gpui::test]
fn split_button_is_one_pill_with_a_centred_label(cx: &mut TestAppContext) {
    for variant in [SplitVariant::Primary, SplitVariant::Secondary] {
        for size in [Size::Sm, Size::Md, Size::Lg] {
            let mut cx = paint(cx, ThemeName::Light, move || {
                SplitButton::new("run", "Run tests").variant(variant).size(size).into_any_element()
            });
            let name = format!("SplitButton {variant:?} {size:?}");
            let outer = Shape::new(bounds(&mut cx, "hz-split-button"), PILL);
            let main = Shape::new(bounds(&mut cx, "hz-button:run-main"), PILL);
            let halves = [
                main,
                Shape::new(bounds(&mut cx, "hz-split-divider"), 0.),
                Shape::new(bounds(&mut cx, "hz-button:run-chevron"), PILL),
            ];
            assert_padding(&name, outer, &halves, PaddingRule::uniform());
            let label = Shape::new(bounds(&mut cx, "hz-button-label:run-main"), 0.);
            assert_padding(&format!("{name} main"), main, &[label], PaddingRule::control());
        }
    }
}
