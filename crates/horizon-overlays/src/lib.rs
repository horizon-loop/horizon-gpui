//! HorizonUI overlays: Dialog, Sheet, Popover, HoverCard, DropdownMenu, ContextMenu, CommandPalette.
//!
//! Every overlay here sits on core's per-window overlay host (`horizon_core::infra::overlay`): placement, outside
//! press and Escape dismissal, nesting, modal focus traps and focus return live there; menus are core's `MenuPanel`.
//! This crate adds the HorizonUI components on top: the dialog and sheet shell, the hover card, dropdown and context
//! menu triggers, and the command palette with its fuzzy matcher. The styled `Popover` is core's
//! (`horizon_core::prelude::Popover`).

mod command_palette;
mod dialog;
pub mod fuzzy;
mod hover_card;
mod menus;

pub use command_palette::{CommandItem, CommandPalette, CommandPaletteEvent, DEFAULT_TABS, default_command_items};
pub use dialog::{Dialog, DialogHandle, DialogSize, Sheet, SheetSide};
pub use hover_card::HoverCard;
pub use menus::{ContextMenu, DropdownMenu, MenuToggle, context_menu_target, default_menu_items};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        CommandItem, CommandPalette, CommandPaletteEvent, ContextMenu, Dialog, DialogHandle, DialogSize, DropdownMenu,
        HoverCard, MenuToggle, Sheet, SheetSide, default_command_items, default_menu_items,
    };
}
