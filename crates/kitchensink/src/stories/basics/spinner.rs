//! Web preview stories `Spinner/*` (`horizon-ui/.design-sync/previews/Spinner.tsx`). The spinners turn,
//! so a shot catches the arc at another angle than the web shot.

use crate::registry::{Story, element_fn};
use gpui::{App, Div, Hsla, ParentElement, Styled, div, px};
use horizon_core::prelude::*;

/// Web: `display: flex; flex-wrap: wrap; align-items: center; gap: 16; padding: 16`.
fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(16.)).p(px(16.))
}

/// Web: `text-hz-sm` line, `display: flex; align-items: center; gap: 8`: a 14px spinner before the text.
fn status_line(id: &'static str, tone: SpinnerTone, text: &'static str, color: Hsla, cx: &App) -> Div {
    let sm = cx.theme().text.sm;
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(sm.size))
        .line_height(px(sm.line_height))
        .text_color(color)
        .child(Spinner::new(id).tone(tone))
        .child(text)
}

/// Web: `<span className="text-hz-fg-muted"><Spinner size={20} /></span>`, then accent and AI at 20px.
fn tones(cx: &App) -> [Div; 3] {
    let muted = cx.theme().color.fg_muted;
    [
        div().flex().text_color(muted).child(Spinner::new("current").size(20.)),
        div().flex().child(Spinner::new("accent").size(20.).tone(SpinnerTone::Accent)),
        div().flex().child(Spinner::new("ai").size(20.).tone(SpinnerTone::Ai)),
    ]
}

pub const TONES: Story = Story {
    component: "Spinner",
    story: "Tones",
    width: 124.,
    height: 52.,
    build: |_, _| element_fn(|_, cx| row().children(tones(cx))),
};

pub const SIZES: Story = Story {
    component: "Spinner",
    story: "Sizes",
    width: 164.,
    height: 64.,
    build: |_, _| {
        element_fn(|_, _| {
            row().children(
                [("s12", 12.), ("s16", 16.), ("s24", 24.), ("s32", 32.)]
                    .map(|(id, size)| Spinner::new(id).size(size).tone(SpinnerTone::Accent)),
            )
        })
    },
};

pub const IN_CONTEXT: Story = Story {
    component: "Spinner",
    story: "InContext",
    width: 257.,
    height: 126.,
    build: |_, _| {
        element_fn(|_, cx| {
            let c = &cx.theme().color;
            row()
                .flex_col()
                .items_start()
                .child(status_line(
                    "indexing",
                    SpinnerTone::Current,
                    "Indexing billing-service (1,284 files)",
                    c.fg_muted,
                    cx,
                ))
                .child(status_line("reading", SpinnerTone::Ai, "Apollo is reading InvoiceService.kt", c.fg, cx))
                .child(Button::new("deploy", "Deploying").variant(ButtonVariant::Primary).loading(true))
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Spinner",
    story: "DarkTheme",
    width: 259.,
    height: 52.,
    build: |_, _| {
        element_fn(|_, cx| {
            let muted = cx.theme().color.fg_muted;
            row()
                .size_full()
                .bg(cx.theme().color.canvas)
                .children(tones(cx))
                .child(status_line("thinking", SpinnerTone::Ai, "Apollo is thinking", muted, cx))
        })
    },
};
