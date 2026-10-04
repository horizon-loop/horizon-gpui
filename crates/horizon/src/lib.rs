//! HorizonUI for GPUI: the one crate apps depend on. It re-exports `horizon-core` (theme, tokens, depth, fonts,
//! icons, surface and the core components) and every component crate.
//!
//! Start with [`Theme::init`] at app launch and register [`Assets`] (`application().with_assets(Assets)`), then
//! build UI from [`prelude`].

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
