//! HorizonUI choice: Radio, RadioGroup, Switch, Slider, ColorSwatchPicker, FileDrop.
//!
//! Radio, RadioGroup, Switch and ColorSwatchPicker are controlled, stateless (`RenderOnce`) components: the owner
//! keeps the value and re-renders on `on_change`. Slider is an entity (it keeps drag state and its own value, with
//! `set_value` for controlled use). FileDrop is stateless and reports dropped or picked paths.

mod file_drop;
mod look;
mod radio;
mod slider;
mod swatch;
mod switch;

pub use file_drop::{FileDrop, FileDropStatus};
pub use radio::{Radio, RadioGroup};
pub use slider::{Slider, SliderEvent, SliderTone};
pub use swatch::ColorSwatchPicker;
pub use switch::Switch;

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        ColorSwatchPicker, FileDrop, FileDropStatus, Radio, RadioGroup, Slider, SliderEvent, SliderTone, Switch,
    };
}
