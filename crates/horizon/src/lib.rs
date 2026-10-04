//! HorizonUI for GPUI: theme tokens, OKLCH colour math, depth recipes and components.
//!
//! Start with [`theme::Theme::init`] at app launch, then read tokens with `cx.theme()` ([`theme::ActiveTheme`]).

pub mod color;
pub mod depth;
pub mod surface;
pub mod theme;
pub mod tokens;

pub use surface::{Surface, surface};
pub use theme::{ActiveTheme, Density, Theme, ThemeName, ThemeOptions};
