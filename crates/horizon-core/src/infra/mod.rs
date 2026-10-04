//! Overlay, field and list infrastructure every component crate builds on: app setup and the window root, floating
//! panels, modal layers, tooltips, menus, list rows and the text field. Owned by the infra slice.
//!
//! Behaviour comes from gpui-base where it fits (window `Root`, focus traps and Tab cycling, the text editing engine)
//! and is HorizonUI's own where gpui-base cannot produce the web look or perf (anchored placement that tracks a
//! scrolling trigger in the same frame, Radix-style dismissal across nested layers, tooltip delays, menus with a
//! gliding highlight). See `skills/horizon-gpui/references/infra.md` for the patterns.
//!
//! ```ignore
//! gpui_platform::application().with_assets(horizon::Assets).run(|cx| {
//!     horizon::infra::init(ThemeOptions::new(ThemeName::Light), cx);
//!     cx.open_window(options, |window, cx| {
//!         let app = cx.new(|cx| MyApp::new(window, cx));
//!         horizon::infra::window_root(app.into(), window, cx)
//!     });
//! });
//! ```

pub mod anchor;
pub mod field;
pub mod list;
pub mod menu;
pub mod overlay;
pub mod popover;
pub mod tooltip;

use crate::theme::{ActiveTheme, Theme, ThemeOptions};
use gpui::{
    AnyView, App, AppContext, Context, Entity, IntoElement, KeyBinding, ParentElement, Render, Styled,
    Window, div, px,
};
use gpui_base::Root;

/// App setup, once before the first window: bundled fonts and the theme ([`Theme::init`]), gpui-base's globals and
/// key bindings, the overlay host plugin, and HorizonUI's key bindings (overlay Escape, menu keys).
pub fn init(options: ThemeOptions, cx: &mut App) {
    Theme::init(options, cx);
    gpui_base::init(cx);
    // HorizonUI scrollbars stay in `ScrollbarMode::Always` and fade themselves (`components::scroll_area`), so gpui-base's
    // visibility hold after each scroll does nothing for them, yet it schedules one redraw of the bar's view when the
    // hold runs out (gpui-base `scrollbar.rs`, `idle_timer_scheduled`): an idle frame 2 s after every scroll. No hold.
    let scrollbar = &mut gpui_base::Theme::global_mut(cx).scrollbar;
    *scrollbar = scrollbar.clone().with_motion(scrollbar.motion().with_idle(std::time::Duration::ZERO));
    Root::register_plugin(cx, overlay::OverlayHost::build);
    cx.bind_keys([KeyBinding::new("escape", overlay::DismissOverlay, Some(overlay::CONTEXT))]);
    menu::bind_keys(cx);
}

/// The window's root view: gpui-base's [`Root`] (Tab cycling, focus traps, overlay plugins) around a frame that
/// paints `theme.color.window` (translucent with glass), sets the base text style (sans, `base` size, `fg`) and holds
/// `content`. Use it as the view returned from `cx.open_window`.
///
/// `content` is embedded uncached: the root re-renders every drawn frame (overlay frames included) and re-renders
/// the content view's `render`, so apps cache their own panes (`entity.cached(..)`, see the skill). A cache here
/// would defeat those nested caches: a cached view that re-renders refreshes every cached view inside it, and any
/// notify in the page dirties every ancestor view (gpui `view.rs:484-511`, `window.rs:2148-2160`).
pub fn window_root(content: AnyView, window: &mut Window, cx: &mut App) -> Entity<Root> {
    let frame = cx.new(|_| WindowFrame { content });
    cx.new(|cx| Root::new(frame, window, cx))
}

/// See [`window_root`].
pub struct WindowFrame {
    content: AnyView,
}

impl WindowFrame {
    pub fn content(&self) -> &AnyView {
        &self.content
    }
}

impl Render for WindowFrame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        base_text_style(div().size_full().bg(theme.color.window), theme).child(self.content.clone())
    }
}

/// The window's base text style (sans, `base` size and line height, `fg`): the window frame's, and the overlay
/// host's, whose layers render outside the frame (gpui-base `Root` plugins sit beside it).
pub(crate) fn base_text_style<E: Styled>(element: E, theme: &Theme) -> E {
    element
        .font_family(theme.font.sans.clone())
        .text_color(theme.color.fg)
        .text_size(px(theme.text.base.size))
        .line_height(px(theme.text.base.line_height))
}

/// Items re-exported by `horizon_core::prelude`. The anchor cell stays at `infra::anchor::Anchor` (`gpui::Anchor`
/// is a different type of the same name).
pub mod prelude {
    pub use super::anchor::{Align, Placement, Side};
    pub use super::field::{FieldSize, TextField, TextFieldEvent, Validation, Well};
    pub use super::list::{GroupLabel, ListRow, ListRowVariant};
    pub use super::menu::{MenuItem, MenuOptions, MenuPanel, open_menu};
    pub use super::overlay::{CloseReason, ModalPlacement, Overlay, OverlayId, ToasterCorner};
    pub use super::popover::{InitialFocus, Popover, PopoverToggle};
    pub use super::tooltip::Tooltip;
}
