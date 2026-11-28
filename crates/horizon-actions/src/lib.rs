//! HorizonUI actions: ButtonGroup, Key, Link, SegmentedControl, SplitButton, ToggleButton, Toolbar, ToolbarSearch,
//! ToolbarSeparator (web `src/components/actions/*`; GPUIX `src/components/actions/*`). `Button` and `IconButton`
//! live in `horizon-core`.

mod group;
mod key;
mod link;
mod roving;
mod segmented;
mod toggle_button;
mod toolbar;

pub use group::{ButtonGroup, GroupButton, SplitButton, SplitMenuItem, SplitVariant};
pub use key::{Key, KeyLive, KeyLook, KeyShape, KeySize, KeyTone};
pub use link::Link;
pub use segmented::{SegmentedControl, SegmentedOption};
pub use toggle_button::ToggleButton;
pub use toolbar::{Toolbar, ToolbarItem, ToolbarSearch, ToolbarSeparator};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        ButtonGroup, GroupButton, SplitButton, SplitMenuItem, SplitVariant, Key, KeyLive, KeyLook, KeyShape, KeySize, KeyTone, Link, SegmentedControl, SegmentedOption, ToggleButton, Toolbar,
        ToolbarItem, ToolbarSearch, ToolbarSeparator,
    };
}
