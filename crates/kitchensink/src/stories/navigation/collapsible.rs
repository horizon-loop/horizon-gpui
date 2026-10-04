//! Web preview stories `Collapsible/*` (`horizon-ui/.design-sync/previews/Collapsible.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{App, Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_navigation::prelude::*;

/// Web `pad`: `padding: 16; width: 380; flex column; gap: 8`.
fn pad() -> Div {
    div().flex().flex_col().gap(px(8.)).p(px(16.)).w(px(380.))
}

/// Web `body`: `<p className="px-2 py-1 text-hz-base text-hz-fg-muted">`.
fn body(text: &'static str, cx: &App) -> Div {
    div().px(px(8.)).py(px(4.)).text_color(cx.theme().color.fg_muted).child(text)
}

/// The web demo collapsible (`isDemo`): "Advanced options" with the default options line.
fn demo(id: &'static str, cx: &App) -> Collapsible {
    Collapsible::new(id).title("Advanced options").child(body("Timeout 30 s · Retries 3 · Verbose logging off", cx))
}

pub const OPEN: Story = Story {
    component: "Collapsible",
    story: "Open",
    width: 380.,
    height: 94.,
    build: |_, _| element_fn(|_, cx| pad().child(demo("advanced", cx).default_open(true).meta("3 options"))),
};

pub const CLOSED: Story = Story {
    component: "Collapsible",
    story: "Closed",
    width: 380.,
    height: 112.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad()
                .child(
                    Collapsible::new("env")
                        .title("Environment variables")
                        .meta("4")
                        .child(body("BILLING_REGION, RATE_TABLE_VERSION, RETRY_LIMIT, WEBHOOK_URL", cx)),
                )
                .child(Collapsible::new("retry").title("Retry policy").child(body("3 attempts with exponential backoff.", cx)))
        })
    },
};

pub const CAPS_GROUP: Story = Story {
    component: "Collapsible",
    story: "CapsGroup",
    width: 380.,
    height: 118.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad()
                .child(
                    Collapsible::new("layout")
                        .variant(CollapsibleVariant::Caps)
                        .title("Layout")
                        .default_open(true)
                        .child(body("Width 320 · Height auto · Padding 16", cx)),
                )
                .child(
                    Collapsible::new("type")
                        .variant(CollapsibleVariant::Caps)
                        .title("Typography")
                        .child(body("Inter 13 / 20", cx)),
                )
        })
    },
};

pub const INLINE_LINK: Story = Story {
    component: "Collapsible",
    story: "InlineLink",
    width: 380.,
    height: 118.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().child(div().child("InvoiceService.kt now reads rates from RateTable.")).child(
                Collapsible::new("details")
                    .variant(CollapsibleVariant::Link)
                    .title("Show details")
                    .default_open(true)
                    .child(body("2 call sites updated, 1 deprecated helper removed, tests unchanged.", cx)),
            )
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Collapsible",
    story: "DarkTheme",
    width: 380.,
    height: 138.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad()
                .bg(cx.theme().color.canvas)
                .child(demo("advanced", cx).default_open(true).meta("3 options"))
                .child(
                    Collapsible::new("env")
                        .title("Environment variables")
                        .meta("4")
                        .child(body("BILLING_REGION, RATE_TABLE_VERSION", cx)),
                )
        })
    },
};
