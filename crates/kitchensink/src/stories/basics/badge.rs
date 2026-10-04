//! Web preview stories `Badge/*` (`horizon-ui/.design-sync/previews/Badge.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;

/// Web: `display: flex; flex-wrap: wrap; align-items: center; gap: 8; padding: 16`.
fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.)).p(px(16.))
}

const TONES: [(Tone, &str); 7] = [
    (Tone::Neutral, "Draft"),
    (Tone::Accent, "New"),
    (Tone::Success, "Passed"),
    (Tone::Warning, "Flaky"),
    (Tone::Danger, "Failed"),
    (Tone::Info, "Queued"),
    (Tone::Ai, "Apollo"),
];

fn badges(variant: BadgeVariant) -> [Badge; 7] {
    TONES.map(|(tone, label)| Badge::new(label).tone(tone).variant(variant))
}

pub const SOFT: Story = Story {
    component: "Badge",
    story: "Soft",
    width: 443.,
    height: 54.,
    build: |_, _| element_fn(|_, _| row().children(badges(BadgeVariant::Soft))),
};

pub const SOLID: Story = Story {
    component: "Badge",
    story: "Solid",
    width: 443.,
    height: 54.,
    build: |_, _| element_fn(|_, _| row().children(badges(BadgeVariant::Solid))),
};

pub const OUTLINE: Story = Story {
    component: "Badge",
    story: "Outline",
    width: 457.,
    height: 54.,
    build: |_, _| element_fn(|_, _| row().children(badges(BadgeVariant::Outline))),
};

pub const SMALL_WITH_ICON: Story = Story {
    component: "Badge",
    story: "SmallWithIcon",
    width: 370.,
    height: 48.,
    build: |_, _| {
        element_fn(|_, _| {
            let small = |label: &'static str, tone: Tone| Badge::new(label).tone(tone).size(BadgeSize::Sm);
            row()
                .child(small("Passed", Tone::Success).icon(IconName::Check))
                .child(small("2 failing", Tone::Danger).icon(IconName::Circle))
                .child(small("main", Tone::Info).icon(IconName::GitBranch))
                .child(small("Apollo", Tone::Ai).icon(IconName::Sparkles))
                .child(small("v0.1.0", Tone::Neutral))
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Badge",
    story: "DarkTheme",
    width: 443.,
    height: 84.,
    build: |_, _| {
        element_fn(|_, cx| {
            let wrap = || div().flex().flex_wrap().gap(px(8.));
            div()
                .size_full()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(16.))
                .bg(cx.theme().color.canvas)
                .child(wrap().children(badges(BadgeVariant::Soft)))
                .child(wrap().children(badges(BadgeVariant::Solid)))
        })
    },
};
