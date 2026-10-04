//! Web preview stories `Banner/*` and `InlineAlert/*`.

use crate::registry::{Story, element_fn};
use gpui::{App, Div, IntoElement, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_core::{Size, Tone};
use horizon_feedback::prelude::*;

/// Web `pad`: `padding: 16; display: flex; flex-direction: column; gap: 12`.
fn pad() -> Div {
    div().flex().flex_col().gap(px(12.)).p(px(16.))
}

/// Web Tones: banners stacked in an `overflow-hidden rounded-hz-card` column. GPUI clips rectangles, so the first and
/// last strips round their own outer corners.
fn rounded_stack(banners: Vec<Banner>, cx: &App) -> Div {
    let r = px(cx.theme().radius.card);
    let n = banners.len();
    div().flex().flex_col().children(banners.into_iter().enumerate().map(move |(i, banner)| {
        let banner = if i == 0 { banner.rounded_t(r) } else { banner };
        if i + 1 == n { banner.rounded_b(r) } else { banner }
    }))
}

fn info() -> Banner {
    Banner::new("info")
        .tone(Tone::Info)
        .title("Sync paused")
        .body("Updating project dependencies. Some features are limited.")
}

fn warning() -> Banner {
    Banner::new("warning").tone(Tone::Warning).title("Low disk space").body("Less than 2 GB left on this volume.")
}

fn danger() -> Banner {
    Banner::new("danger").tone(Tone::Danger).title("Connection lost").body("Retrying in 10 seconds.")
}

fn ai() -> Banner {
    Banner::new("ai").tone(Tone::Ai).title("Apollo").body("Suggestions are available for InvoiceService.kt.")
}

fn manage() -> impl IntoElement {
    Button::new("manage", "Manage").size(Size::Sm).variant(ButtonVariant::Ghost)
}

pub const BANNER_DEFAULT: Story = Story {
    component: "Banner",
    story: "Default",
    width: 577.,
    height: 74.,
    build: |_, _| element_fn(|_, _| pad().child(info())),
};

pub const BANNER_TONES: Story = Story {
    component: "Banner",
    story: "Tones",
    width: 577.,
    height: 242.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().child(rounded_stack(
                vec![
                    info(),
                    warning(),
                    danger(),
                    Banner::new("success").tone(Tone::Success).title("Indexed").body("All 4,120 files are ready."),
                    ai(),
                ],
                cx,
            ))
        })
    },
};

pub const BANNER_WITH_ACTION: Story = Story {
    component: "Banner",
    story: "WithAction",
    width: 526.,
    height: 128.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(warning().action(manage())).child(
                Banner::new("update")
                    .tone(Tone::Accent)
                    .title("Update available")
                    .body("Version 2.4 is ready to install.")
                    .action(Button::new("restart", "Restart").size(Size::Sm).variant(ButtonVariant::Secondary)),
            )
        })
    },
};

pub const BANNER_DARK_THEME: Story = Story {
    component: "Banner",
    story: "DarkTheme",
    width: 577.,
    height: 200.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad()
                .bg(cx.theme().color.canvas)
                .child(rounded_stack(vec![info(), warning().action(manage()), danger(), ai()], cx))
        })
    },
};

/// Web InlineAlert `TONES`.
const TONES: [(Tone, &str, &str); 7] = [
    (Tone::Neutral, "Read-only file", "InvoiceService.kt is generated and can't be edited."),
    (Tone::Accent, "New setting", "Format on save is now on by default."),
    (Tone::Success, "Tests passed", "128 tests passed in 14.2 s."),
    (Tone::Warning, "Deprecated API", "RateTable.legacyLookup will be removed in 3.0."),
    (Tone::Danger, "Migration failed", "Column rate_cents already exists."),
    (Tone::Info, "Indexing", "Search results may be incomplete for a few minutes."),
    (Tone::Ai, "Apollo", "A suggested change is ready to review."),
];

/// Web `grid`: `padding: 16; display: grid; grid-template-columns: 1fr 1fr; gap: 12`.
fn tones_grid() -> Div {
    div()
        .grid()
        .grid_cols(2)
        .gap(px(12.))
        .p(px(16.))
        .children(TONES.map(|(tone, title, body)| InlineAlert::new().tone(tone).title(title).body(body)))
}

pub const INLINE_ALERT_DEFAULT: Story = Story {
    component: "InlineAlert",
    story: "Default",
    width: 348.,
    height: 94.,
    build: |_, _| {
        element_fn(|_, _| {
            div()
                .flex()
                .p(px(16.))
                .child(InlineAlert::new().title("Unsaved changes").body("3 files have changes that aren't committed."))
        })
    },
};

pub const INLINE_ALERT_TONES: Story = Story {
    component: "InlineAlert",
    story: "Tones",
    width: 788.,
    height: 316.,
    build: |_, _| element_fn(|_, _| tones_grid()),
};

pub const INLINE_ALERT_DARK_THEME: Story = Story {
    component: "InlineAlert",
    story: "DarkTheme",
    width: 788.,
    height: 316.,
    build: |_, _| element_fn(|_, cx| tones_grid().bg(cx.theme().color.canvas)),
};
