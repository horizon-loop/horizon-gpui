//! `thought` page (Thinking & selection): ThoughtTrace, SelectionToolbar, InlineSuggestion.
//!
//! Idle at 0 frames: busy traces hold their resting frame (`animated(false)`: still Sparkle, resting spinner and
//! shimmer) and the simulated traces show their settled end until "Play animations" is on; then the busy looks
//! animate in their isolated views and the simulations run from the start. The Play toggle is the first demo row
//! (`measure thought --click 340,140`).

use crate::registry::Page;
use gpui::{App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
use horizon_chat::prelude::*;
use horizon_core::prelude::*;
use horizon_text::{HighlightedLine, Language, highlight};

/// The page's play switch. Rows read `playing`; toggling notifies this view, which re-renders the page rows.
struct Motion {
    playing: bool,
}

impl Render for Motion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        Button::new("thought-motion-toggle", if playing { "Pause" } else { "Play animations" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.playing = !this.playing;
                cx.notify();
            }))
    }
}

fn playing(motion: &Entity<Motion>, cx: &App) -> bool {
    motion.read(cx).playing
}

/// A trace column as wide as a chat message.
fn column() -> Div {
    div().flex().flex_col().w(px(560.))
}

fn row() -> Div {
    div().flex().flex_wrap().items_start().gap(px(24.))
}

pub fn build(page: &mut Page, _window: &mut Window, cx: &mut App) {
    let motion = cx.new(|_| Motion { playing: false });
    page.note("The agent's visible working, actions over a selection and ghosted code suggestions. Busy looks and the simulated traces rest until played.");
    let toggle = motion.clone();
    page.demo("Motion", move |_, _| div().flex().child(toggle.clone()));
    traces(page, &motion);
    toolbars(page, cx);
    suggestions(page, cx);
}

fn steps(live: bool) -> Vec<ThoughtStep> {
    let status = |done: bool| if done { ThoughtStatus::Done } else { ThoughtStatus::Pending };
    vec![
        ThoughtStep::new("read", "Reading InvoiceService.kt", ThoughtStatus::Done).detail("214 lines, one hard-coded rate map"),
        ThoughtStep::new("find", "Finding RateTable usages", ThoughtStatus::Done).detail("3 call sites in billing/"),
        ThoughtStep::new("plan", "Planning the edit", if live { ThoughtStatus::Active } else { ThoughtStatus::Done })
            .detail("Replace the rate map with RateTable.lookup"),
        ThoughtStep::new("tests", "Choosing tests to run", status(!live)),
    ]
}

const REASONING: &str = "InvoiceService.post() builds the rate map inline on every call. RateTable already caches lookups per currency pair, so the map can go. A missing rate should fail fast with a typed error instead of falling back to 1.0, which is what let the March ledger drift. The fix keeps the public signature, so the three call sites in billing/ need no change; InvoiceServiceTest gains a case for an unknown currency.";

const CODE: &str = "fun post(invoice: Invoice): Receipt {
    val rate = rateTable.lookup(invoice.currency)
        ?: throw MissingRateException(invoice.currency)
    return ledger.record(invoice, rate)
}";

fn sources() -> Vec<Source> {
    vec![
        Source::new("1", "RateTable.kt").url("https://docs.example.com/billing/rate-table"),
        Source::new("2", "Ledger drift postmortem").url("https://docs.example.com/postmortems/ledger-drift"),
        Source::new("3", "Currency rounding rules"),
        Source::new("4", "InvoiceServiceTest.kt").url("https://docs.example.com/billing/invoice-service-test"),
        Source::new("5", "A very long source title that does not fit its pill").url("https://docs.example.com/long"),
    ]
}

fn traces(page: &mut Page, motion: &Entity<Motion>) {
    page.heading("ThoughtTrace", Some("Steps, reasoning, search and coding bodies; the header collapses the body (reasoning clamps to four lines)."));
    let m = motion.clone();
    page.demo("Steps, in progress", move |_, cx| {
        let live = playing(&m, cx);
        column().child(ThoughtTrace::new("tt-live", ThoughtTraceData::steps(steps(true))).animated(live))
    });
    page.demo("Steps, settled", |_, _| {
        column().child(ThoughtTrace::new("tt-settled", ThoughtTraceData::steps(steps(false)).elapsed_ms(8_000)))
    });
    page.demo("Collapsed", |_, _| {
        column()
            .gap(px(4.))
            .child(ThoughtTrace::new("tt-collapsed", ThoughtTraceData::steps(steps(false)).elapsed_ms(74_000)).default_collapsed(true))
            .child(ThoughtTrace::new("tt-collapsed-search", ThoughtTraceData::search(sources()).elapsed_ms(5_000)).default_collapsed(true))
    });
    page.demo("Reasoning, collapsed to four lines", |_, _| {
        column().child(
            ThoughtTrace::new("tt-reasoning", ThoughtTraceData::reasoning(REASONING).elapsed_ms(12_000)).default_collapsed(true),
        )
    });
    page.demo("Search", |_, _| {
        column().child(ThoughtTrace::new("tt-search", ThoughtTraceData::search(sources()).elapsed_ms(5_000)))
    });
    page.demo("Coding", |_, _| column().child(ThoughtTrace::new("tt-coding", ThoughtTraceData::coding(CODE).elapsed_ms(3_000))));
    let m = motion.clone();
    page.demo("Simulated steps (Play runs them from the start)", move |_, cx| {
        let live = playing(&m, cx);
        column().child(ThoughtTrace::new("tt-sim-steps", ThoughtTraceData::steps(steps(true))).simulate(true).animated(live))
    });
    let m = motion.clone();
    page.demo("Simulated reasoning and search", move |_, cx| {
        let live = playing(&m, cx);
        row()
            .child(
                div().flex().flex_col().w(px(420.)).child(
                    ThoughtTrace::new("tt-sim-reasoning", ThoughtTraceData::reasoning(REASONING)).simulate(true).animated(live),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(420.))
                    .child(ThoughtTrace::new("tt-sim-search", ThoughtTraceData::search(sources())).simulate(true).animated(live)),
            )
    });
    let m = motion.clone();
    page.demo("Simulated coding", move |_, cx| {
        let live = playing(&m, cx);
        column().child(ThoughtTrace::new("tt-sim-coding", ThoughtTraceData::coding(CODE)).simulate(true).animated(live))
    });
}

/// The last toolbar action, shown under the toolbars.
struct Picked {
    last: Option<(SharedString, SharedString)>,
}

fn toolbars(page: &mut Page, cx: &mut App) {
    page.heading("SelectionToolbar", Some("Describe edits plus keycap actions over the selected text; one tab stop, Left/Right/Home/End, Enter/Space."));
    let picked = cx.new(|_| Picked { last: None });
    let report = |picked: &Entity<Picked>| {
        let picked = picked.clone();
        move |id: &SharedString, text: &SharedString, _: &mut Window, cx: &mut App| {
            picked.update(cx, |p, cx| {
                p.last = Some((id.clone(), text.clone()));
                cx.notify();
            });
        }
    };
    let (p, on_action) = (picked.clone(), report(&picked));
    page.demo("Above (AI actions carry the Sparkle)", move |_, cx| {
        let last: SharedString = match &p.read(cx).last {
            Some((id, text)) => format!("Last action: {id} on \"{text}\"").into(),
            None => "Pick an action".into(),
        };
        let on_action = on_action.clone();
        row()
            .items_center()
            .child(
                SelectionToolbar::new("st-above", "rates.lookup(currency)")
                    .actions([
                        SelectionToolbarAction::new("ask", "Ask").ai(true),
                        SelectionToolbarAction::new("explain", "Explain").ai(true),
                        SelectionToolbarAction::new("refactor", "Refactor").ai(true),
                        SelectionToolbarAction::new("add-to-chat", "Add to chat"),
                        SelectionToolbarAction::new("copy", "Copy"),
                    ])
                    .on_action(move |id, text, window, cx| on_action(id, text, window, cx)),
            )
            .child(Text::new(last).size(TextSize::Sm).color(cx.theme().color.fg_muted))
    });
    let on_action = report(&picked);
    page.demo("Below, with shortcuts", move |_, _| {
        let on_action = on_action.clone();
        div().flex().child(
            SelectionToolbar::new("st-below", "rates.lookup(currency)")
                .anchor(SelectionToolbarAnchor::Below)
                .actions([
                    SelectionToolbarAction::new("ask", "Ask").ai(true).shortcut("⌘L"),
                    SelectionToolbarAction::new("explain", "Explain").ai(true),
                    SelectionToolbarAction::new("copy", "Copy").shortcut("⌘C"),
                ])
                .on_action(move |id, text, window, cx| on_action(id, text, window, cx)),
        )
    });
    let on_action = report(&picked);
    page.demo("Plain actions with icons", move |_, _| {
        let on_action = on_action.clone();
        div().flex().child(
            SelectionToolbar::new("st-plain", "MissingRateException")
                .actions([
                    SelectionToolbarAction::new("rename", "Rename").icon(IconName::Edit).shortcut("F2"),
                    SelectionToolbarAction::new("find", "Find references").icon(IconName::Search),
                    SelectionToolbarAction::new("copy", "Copy").icon(IconName::Copy).shortcut("⌘C"),
                ])
                .on_action(move |id, text, window, cx| on_action(id, text, window, cx)),
        )
    });
    page.demo("Closed (open = false: only the selection)", |_, _| {
        div().flex().child(SelectionToolbar::new("st-closed", "ledger.record(invoice, rate)").open(false))
    });
}

fn kotlin(lines: &[&str]) -> Vec<HighlightedLine> {
    lines.iter().map(|line| highlight(line, Language::Kotlin).remove(0)).collect()
}

/// A host cycling three alternatives with Option+Down, as an editor would.
struct Alternatives {
    index: usize,
    options: [Vec<HighlightedLine>; 3],
    before: Vec<HighlightedLine>,
}

impl Render for Alternatives {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        div().flex().flex_col().w(px(620.)).child(
            InlineSuggestion::new("is-cycle")
                .before(self.before.clone())
                .suggestion(self.options[self.index].clone())
                .index(self.index + 1)
                .total(3)
                .on_next(move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.index = (this.index + 1) % 3;
                        cx.notify();
                    })
                    .ok();
                }),
        )
    }
}

fn suggestions(page: &mut Page, cx: &mut App) {
    page.heading("InlineSuggestion", Some("Ghosted lines with an AI bar; focus the excerpt, then Tab accepts, Esc dismisses, ⌥↓ cycles."));
    let before = kotlin(&[
        "    fun post(invoice: Invoice): Receipt {",
        "        val rate = rateTable.lookup(invoice.currency)",
        "            ?: throw MissingRateException(invoice.currency)",
    ]);
    let alternatives = cx.new(|_| Alternatives {
        index: 0,
        before: before.clone(),
        options: [
            kotlin(&["        val amount = invoice.total.convert(rate)", "        ledger.record(invoice, amount)", "        return Receipt(invoice.id, amount)", "    }"]),
            kotlin(&["        return ledger.record(invoice, rate)", "    }"]),
            kotlin(&["        val receipt = ledger.record(invoice, rate)", "        audit.log(receipt)", "        return receipt", "    }"]),
        ],
    });
    page.demo("Three alternatives (⌥↓ cycles)", move |_, _| alternatives.clone());
    let refund_before = kotlin(&[
        "    fun refund(receipt: Receipt): Receipt {",
        "        val entry = ledger.find(receipt.id)",
        "            ?: throw MissingEntryException(receipt.id)",
    ]);
    let refund = kotlin(&["        val reversal = ledger.reverse(entry)", "        return Receipt(receipt.id, reversal.amount)", "    }"]);
    page.demo("Single suggestion", move |_, _| {
        div().flex().flex_col().w(px(620.)).child(
            InlineSuggestion::new("is-single").before(refund_before.clone()).suggestion(refund.clone()),
        )
    });
}
