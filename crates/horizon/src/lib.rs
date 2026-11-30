//! HorizonUI for GPUI: the one crate apps depend on. It re-exports `horizon-core` (theme, tokens, depth, fonts,
//! icons, surface and the core components), every component crate, and the GPUI it is built on ([`gpui`],
//! [`gpui_platform`]), so an app needs no GPUI dependency of its own and cannot end up with two.
//!
//! Three steps (`samples/hello` in the repo is the whole app):
//!
//! ```ignore
//! use horizon::prelude::*;
//!
//! horizon::gpui_platform::application()
//!     .with_assets(horizon::Assets) // 1. HorizonUI's icons
//!     .run(|cx| {
//!         horizon::init(ThemeOptions::new(ThemeName::Light), cx); // 2. fonts, theme, components
//!         cx.open_window(WindowOptions::default(), |window, cx| {
//!             let view = cx.new(|cx| MyView::new(window, cx));
//!             horizon::infra::window_root(view.into(), window, cx) // 3. each window's root
//!         })
//!         .unwrap();
//!     });
//! ```
//!
//! Then build UI from [`prelude`].

pub use gpui;
pub use gpui_platform;

pub use horizon_core::*;
pub use horizon_actions::*;
pub use horizon_choice::*;
pub use horizon_fields::*;
pub use horizon_data::*;
pub use horizon_tables::*;
pub use horizon_feedback::*;
pub use horizon_overlays::*;
pub use horizon_navigation::*;
pub use horizon_text::*;
pub use horizon_chat::*;
pub use horizon_agents::*;
pub use horizon_shell::*;
pub use horizon_editor::*;

/// App setup, once before the first window: [`infra::init`] (bundled fonts, [`Theme::init`], gpui-base, the overlay
/// host and key bindings) plus the agents crate's tool-call renderer for chat messages (`horizon_agents::init`).
pub fn init(options: ThemeOptions, cx: &mut gpui::App) {
    horizon_core::infra::init(options, cx);
    horizon_agents::init(cx);
}

/// `use horizon::prelude::*;`: every component, the theme and the surface.
pub mod prelude {
    pub use horizon_core::prelude::*;
    pub use horizon_actions::prelude::*;
    pub use horizon_choice::prelude::*;
    pub use horizon_fields::prelude::*;
    pub use horizon_data::prelude::*;
    pub use horizon_tables::prelude::*;
    pub use horizon_feedback::prelude::*;
    pub use horizon_overlays::prelude::*;
    pub use horizon_navigation::prelude::*;
    pub use horizon_text::prelude::*;
    pub use horizon_chat::prelude::*;
    pub use horizon_agents::prelude::*;
    pub use horizon_shell::prelude::*;
    pub use horizon_editor::prelude::*;
}
