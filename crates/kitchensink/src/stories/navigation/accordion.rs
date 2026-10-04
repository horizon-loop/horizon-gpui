//! Web preview stories `Accordion/*` (`horizon-ui/.design-sync/previews/Accordion.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_navigation::prelude::*;
use super::fixtures;

/// Web `pad`: `padding: 16; width: 420`.
fn pad() -> Div {
    div().flex().flex_col().p(px(16.)).w(px(420.))
}



fn plain(id: &'static str) -> Accordion {
    Accordion::new(id).items(fixtures::accordion_items()).default_value(["workspace"])
}

pub const PLAIN: Story = Story {
    component: "Accordion",
    story: "Plain",
    width: 420.,
    height: 244.,
    build: |_, _| element_fn(|_, _| pad().child(plain("settings"))),
};

pub const CARD_SINGLE: Story = Story {
    component: "Accordion",
    story: "CardSingle",
    width: 420.,
    height: 220.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(
                Accordion::new("billing")
                    .items(fixtures::billing_items())
                    .variant(AccordionVariant::Card)
                    .kind(AccordionType::Single)
                    .default_value(["retries"]),
            )
        })
    },
};

pub const MULTIPLE_OPEN: Story = Story {
    component: "Accordion",
    story: "MultipleOpen",
    width: 420.,
    height: 276.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(
                Accordion::new("billing").items(fixtures::billing_items()).kind(AccordionType::Multiple).default_value(["rates", "webhooks"]),
            )
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Accordion",
    story: "DarkTheme",
    width: 420.,
    height: 476.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad()
                .gap(px(16.))
                .pb(px(24.))
                .bg(cx.theme().color.canvas)
                .child(plain("settings"))
                .child(
                    Accordion::new("billing")
                        .items(fixtures::billing_items())
                        .variant(AccordionVariant::Card)
                        .kind(AccordionType::Single)
                        .default_value(["rates"]),
                )
        })
    },
};
