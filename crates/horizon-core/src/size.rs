//! [`Size`]: the control size scale every component shares (web `ControlSize`, `lib/types.ts`).
//!
//! Named like the web prop. `gpui::Size` (the geometry struct) has the same name: with both `use gpui::*` and
//! `use horizon::prelude::*` in scope, write `horizon_core::Size` or import `gpui` items by name.

use crate::theme::Theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Size {
    Sm,
    #[default]
    Md,
    Lg,
}

impl Size {
    /// Control height in px for the theme's density (`h-hz-control-sm/md/lg`).
    pub fn control_height(self, theme: &Theme) -> f32 {
        match self {
            Size::Sm => theme.space.control_sm,
            Size::Md => theme.space.control_md,
            Size::Lg => theme.space.control_lg,
        }
    }
}
