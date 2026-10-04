//! Web preview stories `Radio/*` and `RadioGroup/*` (`horizon-ui/.design-sync/previews/Radio.tsx`,
//! `RadioGroup.tsx`). The web stories are uncontrolled (`defaultValue`); here each group renders that value.

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_choice::prelude::*;
use horizon_core::components::Orientation;
use horizon_core::prelude::*;

/// Web: `display: flex; flex-direction: column; gap: 16; padding: 16; width: <width>`.
fn col(width: f32) -> Div {
    div().flex().flex_col().gap(px(16.)).p(px(16.)).w(px(width))
}

fn line_endings(cr_disabled: bool) -> RadioGroup {
    let cr = Radio::new("cr").label("CR (Classic)");
    let cr = if cr_disabled { cr.disabled(true) } else { cr.description("Rarely used; kept for legacy files") };
    RadioGroup::new("line-endings")
        .aria_label("Line endings")
        .value(Some("lf"))
        .child(Radio::new("lf").label("LF (Unix and macOS)"))
        .child(Radio::new("crlf").label("CRLF (Windows)"))
        .child(cr)
}

/// Web `STRATEGIES`.
fn strategies() -> RadioGroup {
    RadioGroup::new("strategy").aria_label("Merge strategy").value(Some("rebase")).children([
        Radio::new("merge").label("Merge").description("Keep every commit and add a merge commit"),
        Radio::new("rebase").label("Rebase").description("Replay commits on top of the target branch"),
        Radio::new("squash").label("Squash and merge").description("Combine all commits into one"),
    ])
}

pub const RADIO_DEFAULT: Story = Story {
    component: "Radio",
    story: "Default",
    width: 360.,
    height: 134.,
    build: |_, _| element_fn(|_, _| col(360.).child(line_endings(false))),
};

pub const RADIO_STATES: Story = Story {
    component: "Radio",
    story: "States",
    width: 360.,
    height: 148.,
    build: |_, _| {
        element_fn(|_, _| {
            col(360.).child(RadioGroup::new("states").aria_label("States").value(Some("a")).children([
                Radio::new("a").label("Focused").state(ControlState::Focused),
                Radio::new("b").label("Hover").state(ControlState::Hover),
                Radio::new("c").label("Pressed").state(ControlState::Pressed),
                Radio::new("d").label("Disabled").disabled(true),
            ]))
        })
    },
};

/// The web story paints its own dark canvas; compare it with `--theme dark` only.
pub const RADIO_DARK_THEME: Story = Story {
    component: "Radio",
    story: "DarkTheme",
    width: 360.,
    height: 116.,
    build: |_, _| element_fn(|_, cx| col(360.).bg(cx.theme().color.canvas).child(line_endings(true))),
};

pub const GROUP_VERTICAL: Story = Story {
    component: "RadioGroup",
    story: "Vertical",
    width: 380.,
    height: 170.,
    build: |_, _| element_fn(|_, _| col(380.).child(strategies())),
};

pub const GROUP_HORIZONTAL: Story = Story {
    component: "RadioGroup",
    story: "Horizontal",
    width: 380.,
    height: 52.,
    build: |_, _| {
        element_fn(|_, _| {
            col(380.).child(
                RadioGroup::new("layout")
                    .aria_label("Layout")
                    .orientation(Orientation::Horizontal)
                    .value(Some("b"))
                    .children([
                        Radio::new("a").label("Tabs"),
                        Radio::new("b").label("Split"),
                        Radio::new("c").label("Stacked").disabled(true),
                    ]),
            )
        })
    },
};

pub const GROUP_DISABLED: Story = Story {
    component: "RadioGroup",
    story: "Disabled",
    width: 380.,
    height: 84.,
    build: |_, _| {
        element_fn(|_, _| {
            col(380.).child(
                RadioGroup::new("disabled")
                    .aria_label("Disabled")
                    .disabled(true)
                    .value(Some("merge"))
                    .children([Radio::new("merge").label("Merge"), Radio::new("rebase").label("Rebase")]),
            )
        })
    },
};

/// The web story paints its own dark canvas; compare it with `--theme dark` only.
pub const GROUP_DARK_THEME: Story = Story {
    component: "RadioGroup",
    story: "DarkTheme",
    width: 380.,
    height: 170.,
    build: |_, _| element_fn(|_, cx| col(380.).bg(cx.theme().color.canvas).child(strategies())),
};
