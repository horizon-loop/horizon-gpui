//! Web preview stories `PromptComposer/*` and `ModelPicker/*` (`horizon-ui/.design-sync/previews/`).
//!
//! The composer fills its box: shoot as `PromptComposer/<Story>@640`. The picker's 300px panel overflows the web
//! story box (158px wide): shoot `ModelPicker/Open@340`, `ModelPicker/BalancedSelected@340`,
//! `ModelPicker/DarkTheme@340` (the web box then renders 340 wide, so the whole panel is compared).
//! Stories hold the settled frame (reduced motion), as the web shots do.

use crate::registry::{Story, element_fn};
use gpui::{App, AppContext, Div, ParentElement, Styled, div, px};
use horizon_chat::prelude::*;
use horizon_core::prelude::*;

/// Web `box`: `padding: 16; maxWidth: 640`.
fn boxed() -> Div {
    div().flex().flex_col().p(px(16.)).w_full().max_w(px(640.))
}

fn settled(cx: &mut App) {
    cx.global_mut::<Theme>().reduced_motion = true;
}

/// Web `ATTACHED`.
fn attached() -> Vec<Attachment> {
    vec![
        Attachment::new("1", "InvoiceService.kt").kind(FileKind::Kotlin).tokens(1850),
        Attachment::new("2", "RateTable.kt").kind(FileKind::Kotlin).tokens(640),
        Attachment::new("3", "ledger-export.png").size("48 KB"),
    ]
}

/// The zero-content web demo: demo commands, mentions and the Apollo tiers.
fn demo(composer: PromptComposer) -> PromptComposer {
    composer.commands(DEMO_COMMANDS).mentions(DEMO_MENTIONS).models(DEFAULT_MODELS)
}

pub const COMPOSER_RESTING: Story = Story {
    component: "PromptComposer",
    story: "Resting",
    width: 640.,
    height: 134.,
    build: |window, cx| {
        settled(cx);
        let composer = cx.new(|cx| demo(PromptComposer::new("resting", window, cx)));
        element_fn(move |_, _| boxed().child(composer.clone()))
    },
};

pub const COMPOSER_WITH_ATTACHMENTS: Story = Story {
    component: "PromptComposer",
    story: "WithAttachments",
    width: 640.,
    height: 168.,
    build: |window, cx| {
        settled(cx);
        let composer = cx.new(|cx| {
            PromptComposer::new("attachments", window, cx)
                .state(ControlState::Focused)
                .default_value("Refactor InvoiceService to use RateTable and fail fast on a missing rate")
                .commands(DEMO_COMMANDS)
                .models(DEFAULT_MODELS)
                .model("apollo-deep")
                .attachments(attached())
        });
        element_fn(move |_, _| boxed().child(composer.clone()))
    },
};

pub const COMPOSER_SLASH_MENU: Story = Story {
    component: "PromptComposer",
    story: "SlashMenu",
    width: 640.,
    height: 392.,
    build: |window, cx| {
        settled(cx);
        let composer = cx.new(|cx| {
            PromptComposer::new("slash", window, cx)
                .state(ControlState::Focused)
                .default_value("/te")
                .commands(DEMO_COMMANDS)
                .models(DEFAULT_MODELS)
                .model("apollo-balanced")
                .attachments(attached().into_iter().take(1))
        });
        element_fn(move |_, _| boxed().pt(px(240.)).child(composer.clone()))
    },
};

pub const COMPOSER_BUSY: Story = Story {
    component: "PromptComposer",
    story: "Busy",
    width: 640.,
    height: 134.,
    build: |window, cx| {
        settled(cx);
        let composer = cx.new(|cx| {
            demo(PromptComposer::new("busy", window, cx)).busy(true).default_value("Run the billing tests and fix what breaks")
        });
        element_fn(move |_, _| boxed().child(composer.clone()))
    },
};

pub const COMPOSER_PILL_AND_DISABLED: Story = Story {
    component: "PromptComposer",
    story: "PillAndDisabled",
    width: 640.,
    height: 222.,
    build: |window, cx| {
        settled(cx);
        let pill = cx.new(|cx| {
            PromptComposer::new("pill", window, cx)
                .variant(ComposerVariant::Pill)
                .commands(DEMO_COMMANDS)
                .models(DEFAULT_MODELS)
                .model("apollo-fast")
                .attachments(attached().into_iter().take(1))
        });
        let disabled = cx.new(|cx| demo(PromptComposer::new("disabled", window, cx)).disabled(true));
        element_fn(move |_, _| boxed().gap(px(16.)).child(pill.clone()).child(disabled.clone()))
    },
};

pub const COMPOSER_DARK_THEME: Story = Story {
    component: "PromptComposer",
    story: "DarkTheme",
    width: 640.,
    height: 192.,
    build: |window, cx| {
        settled(cx);
        let composer = cx.new(|cx| {
            PromptComposer::new("dark", window, cx)
                .default_value("Add a test for the missing-rate path")
                .commands(DEMO_COMMANDS)
                .models(DEFAULT_MODELS)
                .model("apollo-deep")
                .attachments(attached().into_iter().take(2))
        });
        element_fn(move |_, cx| {
            div().p(px(16.)).pb(px(40.)).w_full().bg(cx.theme().color.canvas).child(div().w_full().max_w(px(608.)).child(composer.clone()))
        })
    },
};

/// Web `pad`: `padding: 16; display: flex; alignItems: flex-start; gap: 16`.
fn pad() -> Div {
    div().flex().items_start().gap(px(16.)).p(px(16.)).size_full()
}

pub const PICKER_OPEN: Story = Story {
    component: "ModelPicker",
    story: "Open",
    width: 340.,
    height: 330.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| pad().child(ModelPicker::new("open").models(DEFAULT_MODELS).default_value(DEFAULT_MODEL_ID).open(true)))
    },
};

pub const PICKER_TRIGGERS: Story = Story {
    component: "ModelPicker",
    story: "Triggers",
    width: 554.,
    height: 62.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| {
            let picker = |id: &'static str| ModelPicker::new(id).models(DEFAULT_MODELS).default_value(DEFAULT_MODEL_ID);
            pad()
                .items_center()
                .child(picker("keycap"))
                .child(picker("compact").compact(true))
                .child(ModelPicker::new("fast").compact(true).models(DEFAULT_MODELS).default_value("apollo-fast"))
                .child(picker("disabled").disabled(true))
        })
    },
};

pub const PICKER_BALANCED_SELECTED: Story = Story {
    component: "ModelPicker",
    story: "BalancedSelected",
    width: 340.,
    height: 330.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| {
            pad().child(ModelPicker::new("balanced").models(DEFAULT_MODELS).default_value("apollo-balanced").open(true))
        })
    },
};

pub const PICKER_DARK_THEME: Story = Story {
    component: "ModelPicker",
    story: "DarkTheme",
    width: 340.,
    height: 340.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| {
            pad()
                .bg(cx.theme().color.canvas)
                .child(ModelPicker::new("dark").models(DEFAULT_MODELS).default_value(DEFAULT_MODEL_ID).open(true))
        })
    },
};
