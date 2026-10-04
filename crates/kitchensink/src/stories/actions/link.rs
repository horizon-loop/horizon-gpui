//! Web preview stories `Link/*` (`horizon-ui/.design-sync/previews/Link.tsx`).

use super::{canvas, column};
use crate::registry::{Story, element_fn};
use gpui::{AnyElement, App, Div, IntoElement, ParentElement, Styled, Window, div, px};
use horizon_actions::prelude::*;
use horizon_core::components::text::{exact_line, exact_line_with};
use horizon_core::prelude::*;

/// Web `col` with `flexDirection: row; flexWrap: wrap; alignItems: center; gap: 20`.
pub const VARIANTS: Story = Story {
    component: "Link",
    story: "Variants",
    width: 382.,
    height: 50.,
    build: |_, _| {
        element_fn(|_, _| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(20.))
                .p(px(16.))
                .child(Link::new("docs", "Open documentation").href("#"))
                .child(Link::new("notes", "Release notes").href("https://example.com").external(true))
                .child(Link::new("skip", "Skip for now").href("#").muted(true))
        })
    },
};

/// Running text with atomic inline links: a wrapping row of word runs (each with its trailing space) and links, the
/// way the web lays out `inline-flex` links inside a paragraph.
fn words(text: &'static str, window: &mut Window, cx: &App) -> Vec<AnyElement> {
    let size = cx.theme().text.sm.size;
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(' ').map_or(rest.len(), |at| at + 1);
        out.push(exact_line(rest[..end].to_string().into(), size, window).into_any_element());
        rest = &rest[end..];
    }
    out
}

fn paragraph(window: &mut Window, cx: &mut App) -> Div {
    let theme = cx.theme();
    let sm = theme.text.sm;
    let (fg, mono) = (theme.color.fg, theme.font.mono.clone());
    let code = exact_line_with("InvoiceService.kt".into(), sm.size, Some(mono), None, window).into_any_element();
    let mut chunks = words("Apollo refactored ", window, cx);
    chunks.push(code);
    chunks.push(exact_line(" ".into(), sm.size, window).into_any_element());
    chunks.extend(words("to read from the new RateTable. ", window, cx));
    chunks.push(Link::new("diff", "View the diff").href("#").into_any_element());
    chunks.extend(words(" or ", window, cx));
    chunks.push(
        div()
            .flex()
            .flex_none()
            .child(Link::new("guide", "read the migration guide").href("https://example.com").external(true))
            .child(exact_line(".".into(), sm.size, window))
            .into_any_element(),
    );
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .max_w(px(380.))
        .text_size(px(sm.size))
        .line_height(px(sm.line_height))
        .text_color(fg)
        .children(chunks)
}

pub const INLINE_IN_TEXT: Story = Story {
    component: "Link",
    story: "InlineInText",
    width: 412.,
    height: 64.,
    build: |_, _| element_fn(|window, cx| column(12.).child(paragraph(window, cx))),
};

pub const IN_FOOTER: Story = Story {
    component: "Link",
    story: "InFooter",
    width: 215.,
    height: 46.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            let xs = theme.text.xs;
            column(12.).child(
                div()
                    .flex()
                    .gap(px(16.))
                    .text_size(px(xs.size))
                    .line_height(px(xs.line_height))
                    .text_color(theme.color.fg_muted)
                    .child(Link::new("privacy", "Privacy").href("#").muted(true))
                    .child(Link::new("terms", "Terms").href("#").muted(true))
                    .child(Link::new("status", "Status page").href("https://example.com").external(true).muted(true)),
            )
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Link",
    story: "DarkTheme",
    width: 161.,
    height: 110.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas(column(12.), cx)
                .child(Link::new("docs", "Open documentation").href("#"))
                .child(Link::new("notes", "Release notes").href("https://example.com").external(true))
                .child(Link::new("skip", "Skip for now").href("#").muted(true))
        })
    },
};
