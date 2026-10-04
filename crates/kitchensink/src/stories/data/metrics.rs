//! Web preview stories `Sparkline/*` and `Stat/*` (`.design-sync/previews/Sparkline.tsx`, `Stat.tsx`).

use super::row;
use crate::registry::{Story, element_fn};
use gpui::{App, Div, IntoElement, ParentElement, SharedString, Styled, div, px};
use horizon_core::Tone;
use horizon_core::prelude::*;
use horizon_data::prelude::*;

const UP: [f32; 20] = [4., 6., 5., 8., 7., 9., 8., 11., 10., 9., 12., 14., 13., 12., 15., 14., 17., 16., 19., 21.];
const DOWN: [f32; 12] = [22., 21., 23., 20., 19., 21., 18., 17., 18., 16., 15., 14.];
const SPIKY: [f32; 13] = [3., 4., 3., 9., 4., 3., 5., 12., 4., 3., 4., 8., 3.];

fn spark(data: &[f32]) -> Sparkline {
    Sparkline::new(data).animate(false)
}

/// Web `L`: `text-hz-xs text-hz-fg-subtle` above the sparkline (`flex-col gap-1`).
fn cell(label: &'static str, sparkline: Sparkline, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(theme.text.xs.size))
                .line_height(px(theme.text.xs.line_height))
                .text_color(theme.color.fg_subtle)
                .child(label),
        )
        .child(sparkline)
}

pub const SPARK_TONES: Story = Story {
    component: "Sparkline",
    story: "Tones",
    width: 712.,
    height: 82.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(20.)
                .child(cell("Requests", spark(&UP).tone(Tone::Accent), cx))
                .child(cell("Uptime", spark(&UP).tone(Tone::Success), cx))
                .child(cell("Errors", spark(&SPIKY).tone(Tone::Danger), cx))
                .child(cell("Apollo runs", spark(&UP).tone(Tone::Ai), cx))
                .child(cell("Queue", spark(&DOWN).tone(Tone::Neutral), cx))
        })
    },
};

pub const SPARK_LINE_ONLY: Story = Story {
    component: "Sparkline",
    story: "LineOnly",
    width: 432.,
    height: 64.,
    build: |_, _| {
        element_fn(|_, _| {
            row(20.)
                .child(spark(&DOWN).tone(Tone::Success).area(false))
                .child(spark(&SPIKY).tone(Tone::Danger).area(false))
                .child(spark(&UP).tone(Tone::Info).area(false))
        })
    },
};

pub const SPARK_SIZES: Story = Story {
    component: "Sparkline",
    story: "Sizes",
    width: 416.,
    height: 72.,
    build: |_, _| {
        element_fn(|_, _| {
            row(20.)
                .child(spark(&UP).width(64.).height(16.))
                .child(spark(&UP))
                .child(spark(&UP).tone(Tone::Ai).width(160.).height(40.))
        })
    },
};

pub const SPARK_FILL_WIDTH: Story = Story {
    component: "Sparkline",
    story: "FillWidth",
    width: 360.,
    height: 72.,
    build: |_, _| {
        element_fn(|_, _| {
            div().p(px(16.)).w(px(360.)).child(Sparkline::new(&UP[..]).fill_width().height(40.).tone(Tone::Accent))
        })
    },
};

pub const SPARK_DARK_THEME: Story = Story {
    component: "Sparkline",
    story: "DarkTheme",
    width: 612.,
    height: 72.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(20.)
                .bg(cx.theme().color.canvas)
                .child(spark(&UP).tone(Tone::Accent))
                .child(spark(&UP).tone(Tone::Success))
                .child(spark(&SPIKY).tone(Tone::Danger).area(false))
                .child(spark(&UP).tone(Tone::Ai).width(160.).height(40.))
        })
    },
};

/// Web: `grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16; padding: 16`, a Card per cell.
fn grid(stats: impl IntoIterator<Item = (&'static str, Stat)>) -> Div {
    div().flex().gap(px(16.)).p(px(16.)).children(
        stats.into_iter().map(|(id, stat)| Card::new(SharedString::from(id)).flex_1().min_w_0().child(stat)),
    )
}

const LATENCY: [f32; 12] = [22., 21., 23., 20., 19., 21., 18., 17., 18., 16., 15., 14.];
const RUNS: [f32; 16] = [3., 5., 4., 8., 7., 11., 10., 14., 13., 17., 16., 21., 20., 24., 23., 28.];
const ERRORS: [f32; 10] = [2., 3., 2., 4., 3., 5., 4., 6., 5., 7.];

fn latency() -> Stat {
    Stat::new("p95 latency", "182").unit("ms").delta(-4.2).spark(&LATENCY[..])
}

fn requests() -> Stat {
    Stat::new("Requests", "1.2M").delta(12.4)
}

fn errors() -> Stat {
    Stat::new("Errors", "37").delta(-18.).tone(Tone::Danger)
}

pub const STAT_WITH_SPARKLINE: Story = Story {
    component: "Stat",
    story: "WithSparkline",
    width: 640.,
    height: 158.,
    build: |_, _| {
        element_fn(|_, _| {
            grid([
                ("latency", latency()),
                ("runs", Stat::new("Apollo runs", "512").delta(22.5).spark(&RUNS[..])),
                ("errors", Stat::new("Error rate", "0.8").unit("%").delta(3.1).tone(Tone::Danger).spark(&ERRORS[..])),
            ])
        })
    },
};

pub const STAT_TONES: Story = Story {
    component: "Stat",
    story: "Tones",
    width: 574.,
    height: 118.,
    build: |_, _| {
        element_fn(|_, _| {
            grid([("requests", requests()), ("errors", errors()), ("queue", Stat::new("Queue", "4").delta(0.).tone(Tone::Neutral))])
        })
    },
};

pub const STAT_WITH_ICON: Story = Story {
    component: "Stat",
    story: "WithIcon",
    width: 582.,
    height: 118.,
    build: |_, _| {
        element_fn(|_, _| {
            grid([
                ("tests", Stat::new("Test runs", "1,284").delta(6.3).icon(IconName::Play)),
                ("branches", Stat::new("Open branches", "17").icon(IconName::GitBranch)),
                ("edits", Stat::new("Apollo edits", "96").tone(Tone::Ai).delta(9.8).icon(IconName::Sparkles)),
            ])
        })
    },
};

pub const STAT_DARK_THEME: Story = Story {
    component: "Stat",
    story: "DarkTheme",
    width: 640.,
    height: 158.,
    build: |_, _| {
        element_fn(|_, cx| {
            grid([("latency", latency()), ("requests", requests()), ("errors", errors())])
                .bg(cx.theme().color.canvas)
                .into_any_element()
        })
    },
};
