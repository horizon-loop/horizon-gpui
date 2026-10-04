//! Web preview stories `Key/*` (`horizon-ui/.design-sync/previews/Key.tsx`).

use super::{canvas, row};
use crate::registry::{Story, element_fn};
use gpui::{ParentElement, Styled, px};
use horizon_actions::prelude::*;
use horizon_core::prelude::*;

fn key(id: &'static str, label: &'static str, icon: IconName) -> Key {
    Key::new(id, icon).label(label)
}

/// The `RunControls` toolbar (`Key/Tones`, `Toolbar/RunControls`).
pub(super) fn run_controls() -> Toolbar {
    Toolbar::new("run-controls")
        .aria_label("Run controls")
        .gap(px(6.))
        .child(key("ask", "Ask Apollo", IconName::Sparkles).tone(KeyTone::Ai).live(KeyLive::Ai).default_pressed(true))
        .child(key("run", "Run", IconName::Play))
        .child(key("debug", "Debug", IconName::Debug))
        .child(key("stop", "Stop", IconName::Stop).tone(KeyTone::Danger))
}

pub const TONES: Story = Story {
    component: "Key",
    story: "Tones",
    width: 226.,
    height: 88.,
    build: |_, _| element_fn(|_, _| row(12.).child(run_controls())),
};

pub const PRESSED_AND_LIVE: Story = Story {
    component: "Key",
    story: "PressedAndLive",
    width: 184.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.).child(
                Toolbar::new("canvas")
                    .aria_label("Canvas tools")
                    .child(key("select", "Select", IconName::Pointer))
                    .child(key("note", "Note", IconName::StickyNote).default_pressed(true).live(KeyLive::Live))
                    .child(key("draw", "Draw", IconName::PenLine).default_pressed(true)),
            )
        })
    },
};

pub const SIZES_AND_SHAPES: Story = Story {
    component: "Key",
    story: "SizesAndShapes",
    width: 228.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(
                    Toolbar::new("md")
                        .aria_label("Medium keys")
                        .child(key("text", "Text", IconName::Type))
                        .child(key("text-round", "Text round", IconName::Type).shape(KeyShape::Round)),
                )
                .child(
                    Toolbar::new("sm")
                        .size(KeySize::Sm)
                        .aria_label("Small keys")
                        .child(key("text", "Text", IconName::Type).size(KeySize::Sm))
                        .child(key("text-round", "Text round", IconName::Type).size(KeySize::Sm).shape(KeyShape::Round)),
                )
        })
    },
};

pub const STATES: Story = Story {
    component: "Key",
    story: "States",
    width: 232.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.).child(
                Toolbar::new("states")
                    .aria_label("Key states")
                    .child(key("zoom-in", "Zoom in", IconName::ZoomIn).state(ControlState::Hover))
                    .child(key("zoom-out", "Zoom out", IconName::ZoomOut).state(ControlState::Pressed))
                    .child(key("fit", "Fit", IconName::Scan).state(ControlState::Focused))
                    .child(key("grid", "Grid", IconName::Grid).disabled(true)),
            )
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Key",
    story: "DarkTheme",
    width: 226.,
    height: 112.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas(row(12.).pb(px(40.)), cx).child(
                Toolbar::new("run-controls")
                    .aria_label("Run controls")
                    .gap(px(6.))
                    .child(key("ask", "Ask Apollo", IconName::Sparkles).tone(KeyTone::Ai).live(KeyLive::Ai).default_pressed(true))
                    .child(key("run", "Run", IconName::Play))
                    .child(key("note", "Note", IconName::StickyNote).default_pressed(true).live(KeyLive::Live))
                    .child(key("stop", "Stop", IconName::Stop).tone(KeyTone::Danger)),
            )
        })
    },
};
