//! Padding rules (skills/horizon-gpui/references/padding.md) on a painted ActionBar: the tray pads every side the
//! same, its edge is never tighter than the gap between its items, and the square action keys follow its corners.

use gpui::{
    AppContext, Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_core::audit::{PaddingRule, Shape, assert_padding};
use horizon_core::components::IconName;
use horizon_core::{ActiveTheme, ThemeName, ThemeOptions, infra};
use horizon_navigation::{ActionBar, ActionBarAction};

struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(24.)).child(
            ActionBar::new("bar")
                .title("InvoiceService.kt")
                .count("3 hunks")
                .on_close(|_, _, _| {})
                .actions([
                    ActionBarAction::new("more", "More", IconName::MoreHorizontal),
                    ActionBarAction::new("share", "Share", IconName::Share),
                    ActionBarAction::new("accept", "Accept", IconName::Check).confirm(true),
                ])
                .w(px(640.)),
        )
    }
}

fn paint(cx: &mut TestAppContext, theme: ThemeName) -> VisualTestContext {
    cx.update(|cx| infra::init(ThemeOptions::new(theme), cx));
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(1000.), px(300.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let host = cx.new(|_| Host);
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

/// Round keys: any radius past half the box is a pill once GPUI clamps it.
const PILL: f32 = 1000.;

const ACTION_KEYS: [&str; 3] = ["hz-key:bar-more", "hz-key:bar-share", "hz-key:bar-accept"];

#[gpui::test]
fn action_bar_pads_evenly_and_keeps_keys_concentric(cx: &mut TestAppContext) {
    for theme in [ThemeName::Light, ThemeName::Dark] {
        let mut cx = paint(cx, theme);
        let (tray_radius, key_radius) = cx.update(|_, cx| (cx.theme().radius.tray, cx.theme().radius.key));
        let tray = Shape::new(bounds(&mut cx, "hz-action-bar"), tray_radius);
        let keys: Vec<_> = ACTION_KEYS.into_iter().map(|key| Shape::new(bounds(&mut cx, key), key_radius)).collect();

        // Edge 8 on every side, at least the 8px gap between close, title, count and keys (the spacer before the
        // keys is a group break). The round close key is left out of the corner rule: it sits 8px from the side but
        // 14px from the top (30px key in a 58px bar), so it never reaches the corner's arc.
        let mut items = vec![
            Shape::new(bounds(&mut cx, "hz-key:bar-close"), PILL),
            Shape::new(bounds(&mut cx, "hz-action-bar-title"), 0.),
            Shape::new(bounds(&mut cx, "hz-action-bar-count"), 0.),
        ];
        items.extend(keys.iter().copied());
        assert_padding("ActionBar", tray, &items, PaddingRule { concentric: false, ..PaddingRule::uniform() });

        // The square action keys follow the tray's corner: key 8 = tray 16 − padding 8.
        let corner = PaddingRule { uniform: false, centred_x: false, boundary_over_gap: false, ..PaddingRule::uniform() };
        assert_padding("ActionBar keys", tray, &keys, corner);
    }
}
