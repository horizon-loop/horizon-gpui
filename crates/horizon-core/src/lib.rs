//! HorizonUI for GPUI: theme tokens, OKLCH colour math, depth recipes and components.
//!
//! Start with [`theme::Theme::init`] at app launch and register [`Assets`] (`application().with_assets(Assets)`),
//! then read tokens with `cx.theme()` ([`theme::ActiveTheme`]) and build UI from [`prelude`].

pub mod assets;
pub mod audit;
pub mod color;
pub mod components;
pub mod depth;
pub mod fonts;
pub mod infra;
pub mod interaction;
pub mod motion;
pub mod size;
pub mod surface;
pub mod theme;
pub mod tokens;
pub mod tone;
pub mod url;

pub use assets::Assets;
pub use interaction::ControlState;
pub use size::Size;
pub use surface::{Surface, surface};
pub use theme::{ActiveTheme, Colors, Density, GlassTuning, Panels, Scale, Theme, ThemeName, ThemeOptions, sp};
pub use tone::{Tone, ToneColors};

/// The core components, the theme and the surface; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::infra::prelude::*;
    pub use crate::assets::Assets;
    pub use crate::components::{
        Badge, BadgeSize, BadgeVariant, Button, ButtonVariant, Card, CardPadding, CatColor, Divider, Groove, Highlight,
        Icon, IconButton, IconName, Kbd, KbdSize, Orientation, Spinner, SpinnerTone, Tag, Text, TextSize, Tray,
        TrayPadding, TrayRadius, inline, stack,
    };
    pub use crate::components::{FileIcon, FileKind, file_kind_from_name};
    pub use crate::components::{Checkbox, CheckedState};
    pub use crate::components::{ScrollArea, SplitPane, SplitSide};
    pub use crate::interaction::ControlState;
    pub use crate::size::Size;
    pub use crate::surface::{Surface, surface};
    pub use crate::theme::{ActiveTheme, GlassTuning, Scale, Theme, ThemeName, ThemeOptions, sp};
    pub use crate::tone::Tone;
}
