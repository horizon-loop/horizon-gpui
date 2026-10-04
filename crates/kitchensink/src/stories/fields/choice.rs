//! Web preview stories `Select/*`, `Combobox/*`, `TagInput/*`.

use super::{col, dark_col};
use crate::registry::{Story, element_fn};
use gpui::{AppContext, Entity, ParentElement, Styled, Window, px};
use horizon_core::prelude::*;
use horizon_fields::prelude::*;

/// Preview `RUNTIMES`.
fn runtimes() -> Vec<SelectOption> {
    vec![
        SelectOption::new("runtime-21", "Runtime 21").description("LTS").icon(IconName::Cpu),
        SelectOption::new("runtime-17", "Runtime 17").description("LTS").icon(IconName::Cpu),
        SelectOption::new("native-image", "Native image").group("Native").icon(IconName::Zap),
        SelectOption::new("native-preview", "Native preview").group("Native").icon(IconName::Zap).disabled(true),
    ]
}

/// Preview `SIMPLE`.
fn simple() -> Vec<SelectOption> {
    vec![
        SelectOption::new("runtime-21", "Runtime 21 · LTS"),
        SelectOption::new("runtime-17", "Runtime 17 · LTS"),
        SelectOption::new("native-image", "Native image"),
    ]
}

/// Preview `BRANCHES`.
pub(crate) fn branches() -> Vec<SelectOption> {
    ["main", "develop", "feature/rate-table", "feature/apollo-panel", "fix/null-checkout", "release/2.4", "hotfix/login-timeout", "chore/bump-deps"]
        .into_iter()
        .map(|branch| SelectOption::plain(branch).icon(IconName::GitBranch))
        .collect()
}

const SUGGESTIONS: [&str; 7] = ["frontend", "backend", "billing", "urgent", "bug", "docs", "refactor"];

// Select --------------------------------------------------------------------------------------------------------

fn select(id: &'static str, options: Vec<SelectOption>, value: &'static str, cx: &mut gpui::App) -> Entity<Select> {
    cx.new(|cx| Select::new(id, cx).options(options).default_value(value))
}

pub const SELECT_DEFAULT: Story = Story {
    component: "Select",
    story: "Default",
    width: 320.,
    height: 112.,
    build: |_, cx| {
        let runtime = select("runtime", runtimes(), "runtime-17", cx);
        let empty = cx.new(|cx| Select::new("empty", cx).options(simple()).placeholder("Choose a runtime"));
        element_fn(move |_, _| col(12., 320.).child(runtime.clone()).child(empty.clone()))
    },
};

pub const SELECT_OPEN: Story = Story {
    component: "Select",
    story: "Open",
    width: 320.,
    height: 280.,
    build: |_, cx| {
        let runtime = cx.new(|cx| Select::new("runtime", cx).options(runtimes()).default_value("runtime-17").default_open(true));
        element_fn(move |_, _| col(12., 320.).min_h(px(280.)).child(runtime.clone()))
    },
};

pub const SELECT_SIZES_AND_STATES: Story = Story {
    component: "Select",
    story: "SizesAndStates",
    width: 320.,
    height: 202.,
    build: |_, cx| {
        let selects = [
            cx.new(|cx| Select::new("small", cx).size(FieldSize::Sm).options(simple()).default_value("runtime-21")),
            cx.new(|cx| Select::new("large", cx).size(FieldSize::Lg).options(simple()).default_value("runtime-21")),
            cx.new(|cx| Select::new("error", cx).validation(Validation::Error).options(simple()).default_value("native-image")),
            cx.new(|cx| Select::new("disabled", cx).disabled(true).options(simple()).default_value("runtime-17")),
        ];
        element_fn(move |_, _| col(12., 320.).children(selects.iter().cloned()))
    },
};

pub const SELECT_DARK: Story = Story {
    component: "Select",
    story: "DarkTheme",
    width: 320.,
    height: 280.,
    build: |_, cx| {
        let runtime = cx.new(|cx| Select::new("runtime", cx).options(runtimes()).default_value("runtime-17").default_open(true));
        element_fn(move |_, cx| dark_col(12., 320., cx).min_h(px(280.)).child(runtime.clone()))
    },
};

// Combobox ------------------------------------------------------------------------------------------------------

fn combobox(id: &'static str, window: &mut Window, cx: &mut gpui::App, build: impl FnOnce(Combobox) -> Combobox) -> Entity<Combobox> {
    cx.new(|cx| build(Combobox::new(id, window, cx).options(branches())))
}

pub const COMBOBOX_DEFAULT: Story = Story {
    component: "Combobox",
    story: "Default",
    width: 340.,
    height: 112.,
    build: |window, cx| {
        let boxes = [
            combobox("branch", window, cx, |c| c.placeholder("Checkout branch…")),
            combobox("branch-selected", window, cx, |c| c.default_value("feature/rate-table")),
        ];
        element_fn(move |_, _| col(12., 340.).children(boxes.iter().cloned()))
    },
};

pub const COMBOBOX_OPEN: Story = Story {
    component: "Combobox",
    story: "Open",
    width: 340.,
    height: 380.,
    build: |window, cx| {
        let open = combobox("branch", window, cx, |c| {
            c.placeholder("Checkout branch…").default_value("feature/rate-table").default_open(true)
        });
        element_fn(move |_, _| col(12., 340.).min_h(px(380.)).child(open.clone()))
    },
};

pub const COMBOBOX_STATES: Story = Story {
    component: "Combobox",
    story: "States",
    width: 340.,
    height: 150.,
    build: |window, cx| {
        let boxes = [
            combobox("small", window, cx, |c| c.size(FieldSize::Sm).default_value("main")),
            combobox("error", window, cx, |c| c.validation(Validation::Error).default_value("release/2.4")),
            combobox("disabled", window, cx, |c| c.disabled(true).default_value("develop")),
        ];
        element_fn(move |_, _| col(12., 340.).children(boxes.iter().cloned()))
    },
};

pub const COMBOBOX_DARK: Story = Story {
    component: "Combobox",
    story: "DarkTheme",
    width: 340.,
    height: 380.,
    build: |window, cx| {
        let open = combobox("branch", window, cx, |c| {
            c.placeholder("Checkout branch…").default_value("feature/rate-table").default_open(true)
        });
        element_fn(move |_, cx| dark_col(12., 340., cx).min_h(px(380.)).child(open.clone()))
    },
};

// TagInput ------------------------------------------------------------------------------------------------------

fn tags(id: &'static str, value: &[&'static str], window: &mut Window, cx: &mut gpui::App, build: impl FnOnce(TagInput) -> TagInput) -> Entity<TagInput> {
    let value: Vec<&'static str> = value.to_vec();
    cx.new(|cx| build(TagInput::new(id, window, cx).default_value(value)))
}

pub const TAG_INPUT_DEFAULT: Story = Story {
    component: "TagInput",
    story: "Default",
    width: 380.,
    height: 116.,
    build: |window, cx| {
        let inputs = [
            tags("labels", &["billing", "refactor"], window, cx, |t| t.suggestions(SUGGESTIONS)),
            tags("empty-labels", &[], window, cx, |t| t.placeholder("Add a label").suggestions(SUGGESTIONS)),
        ];
        element_fn(move |_, _| col(12., 380.).children(inputs.iter().cloned()))
    },
};

pub const TAG_INPUT_AT_LIMIT: Story = Story {
    component: "TagInput",
    story: "AtLimit",
    width: 380.,
    height: 134.,
    build: |window, cx| {
        let full = tags("labels", &["frontend", "urgent", "bug", "docs"], window, cx, |t| t.max(4));
        element_fn(move |_, _| col(12., 380.).child(FormField::new().label("Labels").hint("Up to 4 labels").child(full.clone())))
    },
};

pub const TAG_INPUT_DARK: Story = Story {
    component: "TagInput",
    story: "DarkTheme",
    width: 380.,
    height: 144.,
    build: |window, cx| {
        let inputs = [
            tags("labels", &["billing", "refactor"], window, cx, |t| t.suggestions(SUGGESTIONS)),
            tags("full-labels", &["frontend", "urgent", "bug", "docs"], window, cx, |t| t.max(4)),
        ];
        element_fn(move |_, cx| dark_col(12., 380., cx).children(inputs.iter().cloned()))
    },
};
