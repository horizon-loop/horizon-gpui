//! Gallery section for `horizon-text` (cargo feature `text`): a dev page with a highlighted sample per language, the
//! syntax colours and a streaming-markdown demo behind a Play toggle. Owned by the text slice; see
//! `crate::registry`.
//!
//! `KS_TEXT_PLAY=1` puts the streaming demo first and starts it when the page opens (for `measure text`: frame cost
//! while streaming).

mod samples;
mod stream;

use crate::registry::{Page, Section};
use gpui::{
    App, AppContext, Context, Div, IntoElement, ParentElement, Render, SharedString, StyleRefinement, Styled, Window,
    div, font, prelude::FluentBuilder, px,
};
use horizon_core::prelude::*;
use horizon_text::{
    CodeText, DiffKind, Highlighter, Language, MarkdownDoc, SyntaxKind, diff_background, highlight, highlighted,
    styled_code, syntax_color,
};
use samples::{ANSWER, SAMPLES, Sample};
use std::time::Instant;
use stream::StreamDemo;

pub const SECTIONS: &[Section] = &[Section { id: "text", title: "Text", build: text }];

/// The engine timings: measured on a background thread when the page opens (about 10 ms of highlighting and parsing,
/// which on the main thread would hold up the frame that shows the page), shown when they land.
struct EngineNumbers {
    text: Option<SharedString>,
}

impl EngineNumbers {
    fn new(cx: &mut Context<Self>) -> Self {
        let measuring = cx.background_spawn(async { measure_engine() });
        cx.spawn(async move |this, cx| {
            let text = measuring.await;
            this.update(cx, |this, cx| {
                this.text = Some(text);
                cx.notify();
            })
        })
        .detach();
        EngineNumbers { text: None }
    }
}

impl Render for EngineNumbers {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.text.clone().unwrap_or_else(|| "Measuring…".into());
        Text::new(text).size(TextSize::Sm).color(cx.theme().color.fg_muted)
    }
}

fn text(page: &mut Page, _window: &mut Window, cx: &mut App) {
    let play = std::env::var_os("KS_TEXT_PLAY").is_some_and(|v| v == "1");
    if play {
        streaming(page, true, cx);
    }
    page.note(
        "horizon-text: a line-incremental tokenizer (a Rust port of the web highlight.ts, plus seven languages) and a \
         pulldown-cmark block model with incremental append. No UI components: chat, agents and editor build on it.",
    );
    let numbers = cx.new(EngineNumbers::new);
    page.demo("Measured when this page opened (release build: the numbers are this machine's)", move |_, _| numbers.clone());

    page.heading("Highlighting", Some("One sample per language; colours are the theme's syn-* tokens."));
    for pair in SAMPLES.chunks(2) {
        let (left, right) = (&pair[0], pair.get(1));
        page.row(move |_, cx| {
            div().flex().items_start().gap(px(16.)).child(sample(left, cx)).when_some(right, |row, right| {
                row.child(sample(right, cx))
            })
        });
    }

    page.heading("Syntax colours", Some("SyntaxKind → theme token (plain is fg)."));
    page.row(|_, cx| {
        let theme = cx.theme();
        let (inset, radius, sm) = (theme.color.inset, theme.radius.chip, theme.text.sm);
        let mono = theme.font.mono.clone();
        div().flex().flex_wrap().gap(px(8.)).children(SyntaxKind::ALL.map(|kind| {
            div()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(radius))
                .bg(inset)
                .font_family(mono.clone())
                .text_size(px(sm.size))
                .text_color(syntax_color(kind, &cx.theme().color))
                .child(kind.name())
        }))
    });

    if !play {
        streaming(page, false, cx);
    }
}

fn streaming(page: &mut Page, play: bool, cx: &mut App) {
    page.heading(
        "Streaming markdown",
        Some("Play streams the answer three characters per 16 ms tick: only the tail block is re-parsed, only changed blocks are spliced into the list."),
    );
    let demo = cx.new(|cx| StreamDemo::new(play, cx));
    page.row(move |_, _| {
        div().w_full().h(px(560.)).child(demo.clone().cached(StyleRefinement::default().size_full()))
    });
}

/// A sample as the web CodeBlock: inset card, panel header (file icon, name, language), mono body.
fn sample(sample: &Sample, cx: &mut App) -> Div {
    let theme = cx.theme();
    let (inset, panel, fg, subtle, radius, sm) =
        (theme.color.inset, theme.color.panel, theme.color.fg, theme.color.fg_subtle, theme.radius.card, theme.text.sm);
    let mono_family = theme.font.mono.clone();
    let header = div()
        .h(px(32.))
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .bg(panel)
        .child(FileIcon::new(file_kind_from_name(sample.file)))
        .child(Text::new(sample.file).size(TextSize::Sm).weight(gpui::FontWeight::MEDIUM).color(fg))
        .child(Text::new(sample.language.name()).caps().size(TextSize::Xs).color(subtle));
    let body = div()
        .py(px(10.))
        .font_family(mono_family.clone())
        .text_size(px(sm.size))
        .line_height(px(20.))
        .whitespace_nowrap()
        .overflow_hidden();
    let body = if sample.language == Language::Diff {
        // Diff rows carry a fill: one element per line (short samples only).
        let lines = highlighted(sample.code, Language::Diff, cx);
        let colors = cx.theme().color;
        body.children(lines.iter().map(|line| {
            let text: SharedString = if line.text.is_empty() { " ".into() } else { line.text.to_string().into() };
            div()
                .px(px(12.))
                .when_some(line.diff, |row, kind: DiffKind| row.bg(diff_background(kind, &colors)))
                .text_color(syntax_color(line.spans.first().map_or(SyntaxKind::Plain, |s| s.kind), &colors))
                .child(text)
        }))
    } else {
        let styled = styled_code(sample.code, sample.language, &font(mono_family), cx);
        body.px(px(12.)).child(CodeText::new(styled.text.clone(), styled.runs.clone()))
    };
    div().flex_1().min_w_0().flex().flex_col().rounded(px(radius)).bg(inset).overflow_hidden().child(header).child(body)
}

/// Engine timings on this machine: a 2,000-line Kotlin file, one edited line, the streamed answer.
fn measure_engine() -> SharedString {
    let base = SAMPLES[0].code;
    let mut file = String::new();
    while file.lines().count() < 2_000 {
        file.push_str(base);
        file.push('\n');
    }
    let file: String = file.lines().take(2_000).collect::<Vec<_>>().join("\n");
    let best = |runs: usize, mut f: Box<dyn FnMut()>| {
        (0..runs)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed()
            })
            .min()
            .unwrap_or_default()
    };
    let full = best(9, Box::new(|| drop(highlight(&file, Language::Kotlin))));
    let mut highlighter = Highlighter::new(&file, Language::Kotlin);
    let mut flip = false;
    let edit = best(
        25,
        Box::new(move || {
            flip = !flip;
            highlighter.set_line(1_000, if flip { "    val rate = rateTable.lookup(x)" } else { "fun post() {" });
        }),
    );
    let stream = best(
        5,
        Box::new(|| {
            let mut doc = MarkdownDoc::streaming("");
            for chunk in ANSWER.as_bytes().chunks(3) {
                doc.append(std::str::from_utf8(chunk).unwrap_or(""));
            }
            doc.finish();
        }),
    );
    let appends = ANSWER.len().div_ceil(3);
    let full_parse = best(9, Box::new(|| drop(MarkdownDoc::parse(ANSWER))));
    format!(
        "Highlight 2,000 lines of Kotlin: {:.2} ms · re-highlight one edited line: {:.1} µs · stream the {}-char answer \
         in {} appends: {:.2} ms total ({:.1} µs per append; one full parse: {:.1} µs)",
        full.as_secs_f64() * 1e3,
        edit.as_secs_f64() * 1e6,
        ANSWER.len(),
        appends,
        stream.as_secs_f64() * 1e3,
        stream.as_secs_f64() * 1e6 / appends as f64,
        full_parse.as_secs_f64() * 1e6,
    )
    .into()
}
