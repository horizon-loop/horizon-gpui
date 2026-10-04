//! Web preview stories `ActionBar/*` (`horizon-ui/.design-sync/previews/ActionBar.tsx`).
//!
//! `Floating` turns the entry slide off: the web shot is taken 300 ms after mount (the slide has ended), a native
//! shot draws the first frames, which would catch the bar at the start of its slide.

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_navigation::prelude::*;
use super::fixtures;

/// Web `pad`: `padding: 16; paddingBottom: 32; width: 560`.
fn pad() -> Div {
    div().flex().flex_col().p(px(16.)).pb(px(32.)).w(px(560.))
}


pub const DEFAULT: Story = Story {
    component: "ActionBar",
    story: "Default",
    width: 560.,
    height: 106.,
    build: |_, _| element_fn(|_, _| pad().child(fixtures::demo_action_bar("bar"))),
};

pub const SELECTION_ACTIONS: Story = Story {
    component: "ActionBar",
    story: "SelectionActions",
    width: 560.,
    height: 106.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(ActionBar::new("bar").title("RateTable.kt").count("5 hunks").actions([
                ActionBarAction::new("copy", "Copy", IconName::Copy),
                ActionBarAction::new("discard", "Discard", IconName::Trash),
                ActionBarAction::new("stage", "Stage", IconName::Check).confirm(true),
            ]))
        })
    },
};

pub const FLOATING: Story = Story {
    component: "ActionBar",
    story: "Floating",
    width: 632.,
    height: 192.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            let sm = theme.text.sm;
            div().p(px(16.)).child(
                div()
                    .relative()
                    .overflow_hidden()
                    .rounded(px(theme.radius.card))
                    .bg(theme.color.canvas)
                    .w(px(600.))
                    .h(px(160.))
                    .child(
                        div()
                            .p(px(16.))
                            .text_size(px(sm.size))
                            .line_height(px(sm.line_height))
                            .text_color(theme.color.fg_muted)
                            .child("3 files selected in billing-service. The bar floats at the bottom centre."),
                    )
                    .child(ActionBar::new("bar").floating(true).entry_motion(false).title("3 files").count("billing-service").actions([
                        ActionBarAction::new("move", "Move", IconName::Folder),
                        ActionBarAction::new("delete", "Delete", IconName::Trash),
                        ActionBarAction::new("commit", "Commit", IconName::GitCommit).confirm(true),
                    ])),
            )
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "ActionBar",
    story: "DarkTheme",
    width: 560.,
    height: 122.,
    build: |_, _| element_fn(|_, cx| pad().pb(px(48.)).bg(cx.theme().color.canvas).child(fixtures::demo_action_bar("bar"))),
};
