//! Web preview stories `Counter/*`, `DeltaPill/*` and `ResourceChip/*` (`.design-sync/previews/<Comp>.tsx`).

use super::row;
use crate::registry::{Story, element_fn};
use gpui::{ParentElement, SharedString, Styled, div, px};
use horizon_core::Tone;
use horizon_core::prelude::*;
use horizon_data::prelude::*;

pub const COUNTER_TONES: Story = Story {
    component: "Counter",
    story: "Tones",
    width: 109.,
    height: 48.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(Counter::new(3).tone(Tone::Neutral))
                .child(Counter::new(12).tone(Tone::Accent))
                .child(Counter::new(7).tone(Tone::Danger))
        })
    },
};

pub const COUNTER_OVERFLOW: Story = Story {
    component: "Counter",
    story: "Overflow",
    width: 154.,
    height: 48.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(Counter::new(9))
                .child(Counter::new(42))
                .child(Counter::new(250))
                .child(Counter::new(42).max(9).tone(Tone::Accent))
        })
    },
};

pub const COUNTER_IN_CONTEXT: Story = Story {
    component: "Counter",
    story: "InContext",
    width: 363.,
    height: 52.,
    build: |_, _| {
        element_fn(|window, cx| {
            let theme = cx.theme();
            let (md, fg) = (theme.text.md, theme.color.fg);
            let mut item = |icon, label: &'static str, counter| {
                // Exact advance widths: GPUI ceils text widths, and the web row fills its 363px box to the px.
                let label = horizon_core::components::text::exact_line(label.into(), md.size, window);
                div().flex().items_center().gap(px(6.)).child(Icon::new(icon)).child(label).child(counter)
            };
            let changes = item(IconName::GitBranch, "Changes", Counter::new(12).tone(Tone::Accent));
            let problems = item(IconName::Bell, "Problems", Counter::new(4).tone(Tone::Danger));
            let runs = item(IconName::Play, "Runs", Counter::new(2));
            row(20.)
                .text_size(px(md.size))
                .line_height(px(md.line_height))
                .text_color(fg)
                .child(changes)
                .child(problems)
                .child(runs)
        })
    },
};

pub const COUNTER_DARK_THEME: Story = Story {
    component: "Counter",
    story: "DarkTheme",
    width: 149.,
    height: 48.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(12.)
                .bg(cx.theme().color.canvas)
                .child(Counter::new(3))
                .child(Counter::new(12).tone(Tone::Accent))
                .child(Counter::new(7).tone(Tone::Danger))
                .child(Counter::new(250).max(99))
        })
    },
};

pub const DELTA_BY_SIGN: Story = Story {
    component: "DeltaPill",
    story: "BySign",
    width: 308.,
    height: 52.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(DeltaPill::new(12.4).value("1.2M"))
                .child(DeltaPill::new(-8.1).value("342ms"))
                .child(DeltaPill::new(0.).value("4"))
        })
    },
};

pub const DELTA_TONES: Story = Story {
    component: "DeltaPill",
    story: "Tones",
    width: 495.,
    height: 52.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(DeltaPill::new(0.4).value("98%").tone(Tone::Ai))
                .child(DeltaPill::new(-18.).value("37").tone(Tone::Success))
                .child(DeltaPill::new(22.5).value("512").tone(Tone::Accent))
                .child(DeltaPill::new(3.2).value("14").tone(Tone::Warning))
                .child(DeltaPill::new(1.1).value("61").tone(Tone::Info))
        })
    },
};

pub const DELTA_ONLY: Story = Story {
    component: "DeltaPill",
    story: "DeltaOnly",
    width: 217.,
    height: 52.,
    build: |_, _| {
        element_fn(|_, _| row(12.).child(DeltaPill::new(4.2)).child(DeltaPill::new(-2.7)).child(DeltaPill::new(0.)))
    },
};

pub const DELTA_DARK_THEME: Story = Story {
    component: "DeltaPill",
    story: "DarkTheme",
    width: 404.,
    height: 52.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(12.)
                .bg(cx.theme().color.canvas)
                .child(DeltaPill::new(12.4).value("1.2M"))
                .child(DeltaPill::new(-8.1).value("342ms"))
                .child(DeltaPill::new(0.4).value("98%").tone(Tone::Ai))
                .child(DeltaPill::new(0.).value("4"))
        })
    },
};

fn chip(name: &'static str, cat: CatColor) -> ResourceChip {
    ResourceChip::new(name, name).color(cat)
}

pub const CHIP_COLORS: Story = Story {
    component: "ResourceChip",
    story: "Colors",
    width: 923.,
    height: 56.,
    build: |_, _| {
        element_fn(|_, _| {
            let names = [
                "billing-api",
                "web-console",
                "rate-engine",
                "invoice-worker",
                "auth-gateway",
                "search-index",
                "ledger-db",
                "notify-svc",
            ];
            row(8.).children(names.into_iter().zip(CatColor::ALL).map(|(name, cat)| chip(name, cat)))
        })
    },
};

pub const CHIP_MONOGRAM: Story = Story {
    component: "ResourceChip",
    story: "Monogram",
    width: 376.,
    height: 56.,
    build: |_, _| {
        element_fn(|_, _| {
            row(8.)
                .child(chip("data pipeline", CatColor::Cat1).monogram("DP"))
                .child(chip("billing service", CatColor::Cat4))
                .child(chip("ops console", CatColor::Cat6).monogram("OC"))
        })
    },
};

pub const CHIP_CLICKABLE: Story = Story {
    component: "ResourceChip",
    story: "Clickable",
    width: 560.,
    height: 76.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            let (xs, subtle) = (theme.text.xs, theme.color.fg_subtle);
            let cap = move |label: &'static str, chip: ResourceChip| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .child(chip)
                    .child(div().text_size(px(xs.size)).line_height(px(xs.line_height)).text_color(subtle).child(label))
            };
            let live = |id: &'static str| {
                ResourceChip::new(SharedString::from(id), "billing-api").color(CatColor::Cat4).on_click(|_, _, _| {})
            };
            row(16.)
                .items_start()
                .child(cap("Rest", live("rest")))
                .child(cap("Hover", live("hover").state(ControlState::Hover)))
                .child(cap("Pressed", live("pressed").state(ControlState::Pressed)))
                .child(cap("Focused", live("focused").state(ControlState::Focused)))
                .child(cap(
                    "Disabled",
                    ResourceChip::new("legacy", "legacy-api").color(CatColor::Cat3).on_click(|_, _, _| {}).disabled(true),
                ))
        })
    },
};

pub const CHIP_DARK_THEME: Story = Story {
    component: "ResourceChip",
    story: "DarkTheme",
    width: 463.,
    height: 56.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(8.)
                .bg(cx.theme().color.canvas)
                .child(chip("billing-api", CatColor::Cat4).on_click(|_, _, _| {}))
                .child(chip("web-console", CatColor::Cat6))
                .child(chip("data pipeline", CatColor::Cat1).monogram("DP"))
                .child(chip("legacy-api", CatColor::Cat3).on_click(|_, _, _| {}).disabled(true))
        })
    },
};
