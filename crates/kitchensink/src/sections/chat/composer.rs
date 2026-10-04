//! `composer` page (Prompt composer): PromptComposer and ModelPicker.
//!
//! Idle at 0 frames: the busy composer only pulses after "Send" (or "Run agent") makes it busy; Stop ends it. The
//! first composer is the typing case: `measure composer --click X,Y --type "…"` on its text well.

use crate::registry::Page;
use gpui::{App, AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
use horizon_chat::prelude::*;
use horizon_core::prelude::*;

/// Web `box`: the composer's max width.
const WIDTH: f32 = 640.;

/// What the demo composers last sent; its own small view so a send re-renders only this line.
struct Sent {
    text: Option<SharedString>,
}

impl Render for Sent {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().color.fg_muted;
        let text: SharedString = match &self.text {
            Some(text) => format!("Sent: {text}").into(),
            None => "Press Enter to send; Shift+Enter for a new line; type / or @ for the menus.".into(),
        };
        Text::new(text).size(TextSize::Sm).color(muted).truncate()
    }
}

fn record(sent: &Entity<Sent>, submit: &PromptSubmit, cx: &mut App) {
    let names: Vec<&str> = submit.attachments.iter().map(|a| a.name.as_ref()).collect();
    let mut text = format!("“{}”", submit.text);
    if !names.is_empty() {
        text.push_str(&format!(" with {}", names.join(", ")));
    }
    if let Some(model) = &submit.model {
        text.push_str(&format!(" to {model}"));
    }
    sent.update(cx, |sent, cx| {
        sent.text = Some(text.into());
        cx.notify();
    });
}

fn column() -> gpui::Div {
    div().flex().flex_col().gap(px(8.)).w_full().max_w(px(WIDTH))
}

pub fn build(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.note("The message box: an auto-growing text well, attachment chips, slash and @ menus, a model picker and Send/Stop.");

    let sent = cx.new(|_| Sent { text: None });
    let composer = {
        let sent = sent.clone();
        cx.new(|cx| {
            PromptComposer::new("composer-main", window, cx)
                .commands(DEMO_COMMANDS)
                .mentions(DEMO_MENTIONS)
                .models(DEFAULT_MODELS)
                .attachments([Attachment::new("a-invoice", "InvoiceService.kt").kind(FileKind::Kotlin).tokens(1850)])
                .on_submit(move |submit, _, cx| record(&sent, submit, cx))
        })
    };
    page.demo("Rounded", move |_, _| column().child(composer.clone()).child(sent.clone()));

    // Send makes the composer busy (the "agent" works: AI border, pulse, shimmer); Stop ends it and puts the prompt
    // back, so the demo replays. Animations run only while busy. The callbacks run inside the composer's update, so
    // the changes are deferred.
    const AGENT_PROMPT: &str = "Run the billing tests and fix what breaks";
    let agent = cx.new(|cx| {
        let (start, stop) = (cx.entity().downgrade(), cx.entity().downgrade());
        PromptComposer::new("composer-agent", window, cx)
            .commands(DEMO_COMMANDS)
            .mentions(DEMO_MENTIONS)
            .models(DEFAULT_MODELS)
            .model("apollo-balanced")
            .default_value(AGENT_PROMPT)
            .on_submit(move |_, window, cx| {
                let start = start.clone();
                window.defer(cx, move |_, cx| {
                    let _ = start.update(cx, |composer, cx| composer.set_busy(true, cx));
                });
            })
            .on_stop(move |window, cx| {
                let stop = stop.clone();
                window.defer(cx, move |window, cx| {
                    let _ = stop.update(cx, |composer, cx| {
                        composer.set_busy(false, cx);
                        composer.set_value(AGENT_PROMPT, window, cx);
                    });
                });
            })
    });
    page.demo("Agent working (Send to start, Stop to end)", move |_, _| column().child(agent.clone()));

    let pill = cx.new(|cx| {
        PromptComposer::new("composer-pill", window, cx)
            .variant(ComposerVariant::Pill)
            .commands(DEMO_COMMANDS)
            .mentions(DEMO_MENTIONS)
            .models(DEFAULT_MODELS)
            .model("apollo-fast")
            .attachments([Attachment::new("p-rate", "RateTable.kt").kind(FileKind::Kotlin).tokens(640)])
    });
    page.demo("Pill", move |_, _| column().child(pill.clone()));

    let disabled = cx.new(|cx| {
        PromptComposer::new("composer-disabled", window, cx).models(DEFAULT_MODELS).disabled(true)
    });
    page.demo("Disabled", move |_, _| column().child(disabled.clone()));

    page.heading("Model picker", Some("Keycap trigger opening down, compact ghost trigger opening up (toolbars), disabled."));
    page.demo("Triggers", |_, _| {
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(ModelPicker::new("picker-keycap").models(DEFAULT_MODELS).default_value(DEFAULT_MODEL_ID))
            .child(ModelPicker::new("picker-compact").compact(true).models(DEFAULT_MODELS).default_value("apollo-fast"))
            .child(ModelPicker::new("picker-disabled").models(DEFAULT_MODELS).default_value(DEFAULT_MODEL_ID).disabled(true))
    });
}
