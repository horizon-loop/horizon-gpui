//! Gallery sections for `horizon-feedback` (cargo feature `feedback`). Owned by the feedback slice; see
//! `crate::registry`.
//!
//! - `feedback` (Alerts & states): ConfirmPopover and toasts first (overlay triggers in reach of `measure --click`),
//!   then banners, inline alerts, empty states and error cards. Nothing animates at rest.
//! - `progress` (Progress & loading): loaders, bars, rings, steps and skeletons. Everything animated holds its resting
//!   frame until "Play animations" is on, so the page idles at 0 frames.

mod alerts;
mod progress;

use crate::registry::Section;

pub const SECTIONS: &[Section] = &[
    Section { id: "feedback", title: "Alerts & states", build: alerts::build },
    Section { id: "progress", title: "Progress & loading", build: progress::build },
];
