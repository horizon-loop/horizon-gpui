//! HorizonUI for GPUI: theme tokens, OKLCH colour math, depth recipes and components.
//!
//! Start with [`theme::Theme::init`] at app launch and register [`Assets`] (`application().with_assets(Assets)`),
//! then read tokens with `cx.theme()` ([`theme::ActiveTheme`]) and build UI from [`prelude`].

pub mod assets;
pub mod color;
pub mod components;
pub mod depth;
pub mod fonts;
pub mod infra;
pub mod surface;
pub mod theme;
pub mod tokens;

pub use assets::Assets;
pub use surface::{Surface, surface};
pub use theme::{ActiveTheme, Density, Theme, ThemeName, ThemeOptions};

/// The core components, the theme and the surface; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::infra::prelude::*;
    pub use crate::assets::Assets;
    pub use crate::components::{Card, CardPadding, CardState, CatColor, Icon, IconName, Tag, Text, TextSize};
    pub use crate::surface::{Surface, surface};
    pub use crate::theme::{ActiveTheme, Theme, ThemeName, ThemeOptions};
}
