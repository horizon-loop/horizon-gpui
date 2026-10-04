//! HorizonUI components: `RenderOnce` builders that read the theme from `cx.theme()`.

pub mod badge;
pub mod button;
pub mod card;
pub mod checkbox;
pub mod file_icon;
pub mod foundations;
pub mod icon;
pub mod kbd;
pub mod scroll_area;
pub mod spinner;
pub mod split_pane;
pub mod tag;
pub mod text;

pub use badge::{Badge, BadgeSize, BadgeVariant};
pub use button::{Button, ButtonVariant, IconButton};
pub use card::{Card, CardPadding};
pub use checkbox::{Checkbox, CheckedState};
pub use file_icon::{FileIcon, FileKind, file_kind_from_name};
pub use foundations::{Divider, Groove, Highlight, Orientation, Tray, TrayPadding, TrayRadius, inline, stack};
pub use icon::{Icon, IconName, icon_svg};
pub use kbd::{Kbd, KbdSize};
pub use scroll_area::ScrollArea;
pub use spinner::{Spinner, SpinnerTone};
pub use split_pane::{SplitPane, SplitSide};
pub use tag::{CatColor, Tag};
pub use text::{Text, TextSize};
