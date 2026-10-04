//! HorizonUI fields: TextArea, SearchField, NumberField, Select, Combobox, FormField, InlineEdit, ShortcutInput, TagInput.
//!
//! Stateful controls (everything with an editor, a list or retained state) are entities created once by their owner
//! (`cx.new(|cx| Select::new(..))`) and follow core's `TextField` pattern; `FormField` is a stateless `RenderOnce`.
//! The crate binds its keys itself the first time a control is created (see `keys`).

mod combobox;
mod form_field;
mod grow;
mod inline_edit;
mod keys;
mod look;
mod number_field;
mod option_list;
mod search_field;
mod select;
mod shortcut_input;
mod tag_input;
mod text_area;

pub use combobox::{Combobox, ComboboxEvent};
pub use form_field::{FormField, FormFieldOrientation};
pub use inline_edit::{InlineEdit, InlineEditEvent};
pub use number_field::{NumberField, NumberFieldEvent};
pub use option_list::SelectOption;
pub use search_field::SearchField;
pub use select::{Select, SelectEvent};
pub use shortcut_input::{ShortcutInput, ShortcutInputEvent};
pub use tag_input::{TagInput, TagInputEvent};
pub use text_area::{TextArea, TextAreaEvent};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        Combobox, ComboboxEvent, FormField, FormFieldOrientation, InlineEdit, InlineEditEvent, NumberField,
        NumberFieldEvent, SearchField, Select, SelectEvent, SelectOption, ShortcutInput, ShortcutInputEvent, TagInput,
        TagInputEvent, TextArea, TextAreaEvent,
    };
}
