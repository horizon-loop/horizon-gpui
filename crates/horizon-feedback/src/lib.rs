//! HorizonUI feedback: Banner, ConfirmPopover, EmptyState, ErrorCard, InlineAlert, Loader, ProgressBar, ProgressRing,
//! ProgressSteps, Skeleton, Toast, Toaster.
//!
//! Everything that animates (Loader, Skeleton, the indeterminate and AI progress looks, the active step's spinner,
//! toast entrances) renders in a small isolated cached view ([`horizon_core::motion::isolated`]) that requests
//! frames only while it animates and none under reduced motion.
//!
//! One-shot mount entrances the web plays on first paint (`hz-animate-slide-up` on EmptyState) are not ported: in a
//! virtualized list a row re-entering the viewport would replay them.

mod alert;
mod confirm_popover;
mod easing;
mod empty_state;
mod error_card;
mod glyph;
mod loader;
mod paint;
mod progress;
mod progress_steps;
mod skeleton;
mod toaster;
mod tween;

pub use alert::{Banner, InlineAlert};
/// A CSS-style `260ms hz-ease-out` value transition for stateless components (see the `tween` module docs).
pub use tween::value as tween_value;
pub use confirm_popover::{ConfirmPopover, ConfirmTone};
pub use empty_state::{EmptyState, EmptyStateSize};
pub use error_card::ErrorCard;
pub use loader::{Loader, LoaderTone, LoaderVariant};
pub use progress::{ProgressBar, ProgressRing, ProgressSize, ProgressTone};
pub use progress_steps::{ProgressStep, ProgressSteps, StepStatus, StepsOrientation};
pub use skeleton::{Skeleton, SkeletonRadius};
pub use toaster::{
    DEFAULT_DURATION as TOAST_DURATION, EXIT as TOAST_EXIT, ToastCard, ToastEntry, ToastOptions, ToastStore, Toaster,
    ToasterPosition, Toasts, toast,
};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        Banner, ConfirmPopover, ConfirmTone, EmptyState, EmptyStateSize, ErrorCard, InlineAlert, Loader, LoaderTone,
        LoaderVariant, ProgressBar, ProgressRing, ProgressSize, ProgressStep, ProgressSteps, ProgressTone, Skeleton,
        SkeletonRadius, StepStatus, StepsOrientation, ToastCard, ToastOptions, Toaster, ToasterPosition, toast,
    };
}
