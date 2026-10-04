//! Web preview stories `HoverCard/*` (`horizon-ui/.design-sync/previews/HoverCard.tsx`). The card
//! overflows the web story box: shoot as `HoverCard/Default@360,HoverCard/PersonCard@480,HoverCard/DarkTheme@360`.

use super::{settled, stage};
use crate::registry::{Story, element_fn};
use gpui::{FontWeight, IntoElement, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_data::prelude::*;
use horizon_overlays::prelude::*;

/// Web demo stats.
const STATS: [(&str, &str); 3] = [("Uptime", "99.98%"), ("Latency", "42 ms"), ("Deploys", "18")];

/// The zero-prop web demo: a payments-service chip with a description and three stats.
fn service() -> HoverCard {
    HoverCard::new("service", |_, cx| {
        let theme = cx.theme();
        let (muted, subtle) = (theme.color.fg_muted, theme.color.fg_subtle);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .child(Text::new("payments-service").size(TextSize::Md).weight(FontWeight::SEMIBOLD))
                    .child(div().mt(px(2.)).child(Text::new("Handles invoices, refunds and ledger sync.").size(TextSize::Md).color(muted))),
            )
            .child(div().flex().gap(px(8.)).children(STATS.map(|(label, value)| {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(2.))
                    .child(Text::new(label).size(TextSize::Xs).color(subtle))
                    .child(Text::new(value).size(TextSize::Md).weight(FontWeight::MEDIUM))
            })))
    })
    .default_open(true)
    .trigger(ResourceChip::new("service-chip", "payments-service").on_click(|_, _, _| {}))
}

pub const DEFAULT: Story = Story {
    component: "HoverCard",
    story: "Default",
    width: 360.,
    height: 420.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| stage(420., cx).child(service()))
    },
};

pub const PERSON_CARD: Story = Story {
    component: "HoverCard",
    story: "PersonCard",
    width: 480.,
    height: 420.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| {
            stage(420., cx).child(
                HoverCard::new("person", |_, cx| {
                    let theme = cx.theme();
                    let (muted, subtle) = (theme.color.fg_muted, theme.color.fg_subtle);
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(Avatar::new("Ada Lovelace").size(AvatarSize::S32).presence(Presence::Online))
                                .child(
                                    div()
                                        .child(Text::new("Ada Lovelace").size(TextSize::Base).weight(FontWeight::MEDIUM))
                                        .child(Text::new("Billing platform · owner of RateTable").size(TextSize::Xs).color(subtle)),
                                ),
                        )
                        .child(Text::new("Reviewed 14 changes in billing-service this week.").size(TextSize::Sm).color(muted))
                        .child(div().flex().child(Badge::new("Reviewer")))
                })
                .side(Side::Right)
                .default_open(true)
                .trigger(ResourceChip::new("person-chip", "Ada Lovelace").on_click(|_, _, _| {}))
                .into_any_element(),
            )
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "HoverCard",
    story: "DarkTheme",
    width: 360.,
    height: 420.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| stage(420., cx).child(service()))
    },
};
