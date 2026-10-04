//! Gallery section for `horizon-fields` (cargo feature `fields`): every field in its realistic states. Owned by the
//! fields slice; see `crate::registry`. One page of short rows (the page is a virtualized list); every stateful
//! control is an entity created once here.
//!
//! The Select and Combobox come first so `measure fields --click X,Y` opens them without scrolling (the first demo
//! row's triggers sit at y ≈ 150 in the default 1200×800 window; read them off a `shot`). Idle at 0 frames: nothing
//! animates at rest (the ShortcutInput pulse shows only while it records, a new tag pops in for 180 ms).

use crate::registry::{Page, Section};
use gpui::{App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
use horizon_core::prelude::*;
use horizon_fields::prelude::*;

pub const SECTIONS: &[Section] = &[Section { id: "fields", title: "Fields", build: fields }];

/// A wrapping row of controls.
fn row() -> Div {
    div().flex().flex_row().flex_wrap().items_start().gap(px(16.))
}

/// A fixed-width column (a control's width, like the web stories' boxes).
fn col(width: f32) -> Div {
    div().flex().flex_col().gap(px(12.)).w(px(width))
}

/// Shows the last value a control reported.
struct Echo {
    text: SharedString,
}

impl Render for Echo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().color.fg_muted;
        Text::new(self.text.clone()).size(TextSize::Sm).color(muted)
    }
}

fn echo(text: &str, cx: &mut App) -> Entity<Echo> {
    cx.new(|_| Echo { text: text.to_owned().into() })
}

fn say(echo: &Entity<Echo>, text: String, cx: &mut App) {
    echo.update(cx, |echo, cx| {
        echo.text = text.into();
        cx.notify();
    });
}

fn runtimes() -> Vec<SelectOption> {
    vec![
        SelectOption::new("runtime-21", "Runtime 21").description("LTS").icon(IconName::Cpu),
        SelectOption::new("runtime-17", "Runtime 17").description("LTS").icon(IconName::Cpu),
        SelectOption::new("native-image", "Native image").group("Native").icon(IconName::Zap),
        SelectOption::new("native-preview", "Native preview").group("Native").icon(IconName::Zap).disabled(true),
    ]
}

fn branches() -> Vec<SelectOption> {
    ["main", "develop", "feature/rate-table", "feature/apollo-panel", "fix/null-checkout", "release/2.4", "hotfix/login-timeout", "chore/bump-deps"]
        .into_iter()
        .map(|branch| SelectOption::plain(branch).icon(IconName::GitBranch))
        .collect()
}

fn fields(page: &mut Page, window: &mut Window, cx: &mut App) {
    pickers(page, window, cx);
    tags(page, window, cx);
    text_areas(page, window, cx);
    search_and_numbers(page, window, cx);
    form_fields(page, window, cx);
    inline_and_shortcuts(page, window, cx);
}

fn pickers(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Select and Combobox", Some("Arrows, Home/End, typeahead, Enter; the Combobox filters as you type and keeps focus."));
    let picked = echo("Runtime: runtime-17", cx);
    let runtime = cx.new(|cx| {
        let picked = picked.clone();
        Select::new("gallery-runtime", cx)
            .options(runtimes())
            .default_value("runtime-17")
            .on_change(move |value, _, cx| say(&picked, format!("Runtime: {value}"), cx))
    });
    let branch = cx.new(|cx| {
        let picked = picked.clone();
        Combobox::new("gallery-branch", window, cx)
            .options(branches())
            .placeholder("Checkout branch…")
            .on_change(move |value, _, cx| say(&picked, format!("Branch: {value}"), cx))
    });
    page.demo("Select · Combobox", move |_, _| {
        row().child(col(280.).child(runtime.clone())).child(col(300.).child(branch.clone())).child(picked.clone())
    });

    let states = [
        cx.new(|cx| Select::new("gallery-select-empty", cx).options(runtimes()).placeholder("Choose a runtime")),
        cx.new(|cx| Select::new("gallery-select-error", cx).options(runtimes()).default_value("native-image").validation(Validation::Error)),
        cx.new(|cx| Select::new("gallery-select-disabled", cx).options(runtimes()).default_value("runtime-21").disabled(true)),
    ];
    page.demo("Select: placeholder, error, disabled", move |_, _| row().children(states.iter().map(|s| col(240.).child(s.clone()))));

    let sizes: [gpui::AnyView; 3] = [
        cx.new(|cx| Select::new("gallery-select-sm", cx).size(FieldSize::Sm).options(runtimes()).default_value("runtime-21")).into(),
        cx.new(|cx| Combobox::new("gallery-combobox-sm", window, cx).size(FieldSize::Sm).options(branches()).default_value("main"))
            .into(),
        cx.new(|cx| Select::new("gallery-select-lg", cx).size(FieldSize::Lg).options(runtimes()).default_value("runtime-21")).into(),
    ];
    page.demo("Sizes: sm, sm combobox, lg", move |_, _| row().children(sizes.iter().map(|s| col(240.).child(s.clone()))));

    let combo_states = [
        cx.new(|cx| Combobox::new("gallery-combobox-error", window, cx).options(branches()).default_value("release/2.4").validation(Validation::Error)),
        cx.new(|cx| Combobox::new("gallery-combobox-disabled", window, cx).options(branches()).default_value("develop").disabled(true)),
    ];
    page.demo("Combobox: error, disabled", move |_, _| row().children(combo_states.iter().map(|s| col(280.).child(s.clone()))));
}

fn tags(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Tag input", Some("Enter or comma adds, Backspace removes the last tag; suggestions below while focused."));
    const SUGGESTIONS: [&str; 7] = ["frontend", "backend", "billing", "urgent", "bug", "docs", "refactor"];
    let labels = cx.new(|cx| TagInput::new("gallery-labels", window, cx).default_value(["billing", "refactor"]).suggestions(SUGGESTIONS));
    let empty = cx.new(|cx| TagInput::new("gallery-labels-empty", window, cx).placeholder("Add a label").suggestions(SUGGESTIONS));
    page.demo("With suggestions", move |_, _| row().child(col(380.).child(labels.clone())).child(col(380.).child(empty.clone())));
    let full = cx.new(|cx| TagInput::new("gallery-labels-full", window, cx).default_value(["frontend", "urgent", "bug", "docs"]).max(4));
    let disabled =
        cx.new(|cx| TagInput::new("gallery-labels-disabled", window, cx).default_value(["infra", "docs"]).disabled(true));
    page.demo("At the limit (4) · disabled", move |_, _| {
        row()
            .child(col(380.).child(FormField::new().label("Labels").hint("Up to 4 labels").child(full.clone())))
            .child(col(380.).child(disabled.clone()))
    });
}

fn text_areas(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Text area", Some("Grows with its content from 3 to 12 rows, then scrolls."));
    let areas = [
        cx.new(|cx| TextArea::new("gallery-description", window, cx).placeholder("Describe the change…")),
        cx.new(|cx| {
            TextArea::new("gallery-commit", window, cx)
                .default_value("Refactor InvoiceService to use RateTable.\nRate lookup moves out of the service layer.")
        }),
    ];
    page.demo("Default · with text", move |_, _| row().children(areas.iter().map(|a| col(380.).child(a.clone()))));
    let states = [
        cx.new(|cx| {
            TextArea::new("gallery-snippet", window, cx)
                .mono(true)
                .state(ControlState::Focused)
                .default_value("val rate = table.lookup(plan)\nval total = rate * units")
        }),
        cx.new(|cx| TextArea::new("gallery-locked", window, cx).disabled(true).default_value("Locked while the review is open")),
    ];
    page.demo("Mono focused · disabled", move |_, _| row().children(states.iter().map(|a| col(380.).child(a.clone()))));
}

fn search_and_numbers(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Search field", Some("Magnifier, clear button while non-empty, shortcut hint while empty, spinner while loading."));
    let searches = [
        cx.new(|cx| SearchField::new("gallery-search-everywhere", cx).shortcut(["⌘", "K"]).placeholder("Search everywhere")),
        cx.new(|cx| SearchField::new("gallery-search", cx).default_value("rate table")),
        cx.new(|cx| SearchField::new("gallery-searching", cx).loading(true).default_value("RateTable")),
    ];
    page.demo("Shortcut · value · loading", move |_, _| row().children(searches.iter().map(|s| col(300.).child(s.clone()))));
    let sizes = [
        cx.new(|cx| SearchField::new("gallery-search-sm", cx).size(FieldSize::Sm).placeholder("Filter files")),
        cx.new(|cx| SearchField::new("gallery-search-lg", cx).size(FieldSize::Lg).placeholder("Filter files")),
        cx.new(|cx| SearchField::new("gallery-search-disabled", cx).disabled(true).placeholder("Indexing…")),
    ];
    page.demo("Small · large · disabled", move |_, _| row().children(sizes.iter().map(|s| col(300.).child(s.clone()))));

    page.heading("Number field", Some("Up/Down or the chevrons step and clamp; typing commits on Enter or blur."));
    let numbers = [
        cx.new(|cx| NumberField::new("gallery-font-size", window, cx).default_value(12.).unit("px")),
        cx.new(|cx| NumberField::new("gallery-indent", window, cx).default_value(4.).max(8.)),
        cx.new(|cx| NumberField::new("gallery-ratio", window, cx).default_value(0.5).step(0.1).max(1.)),
    ];
    page.demo("Units · max 8 · step 0.1", move |_, _| row().children(numbers.iter().map(|n| col(240.).child(n.clone()))));
    let states = [
        cx.new(|cx| NumberField::new("gallery-number-sm", window, cx).size(FieldSize::Sm).default_value(4.)),
        cx.new(|cx| NumberField::new("gallery-number-lg", window, cx).size(FieldSize::Lg).default_value(16.)),
        cx.new(|cx| NumberField::new("gallery-number-disabled", window, cx).disabled(true).default_value(8.)),
    ];
    page.demo("Small · large · disabled", move |_, _| row().children(states.iter().map(|n| col(240.).child(n.clone()))));
}

fn form_fields(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Form field", Some("Label, hint and validation message around any control."));
    let branch = cx.new(|cx| TextField::new("gallery-ff-branch", window, cx).default_value("main").validation(Validation::Error));
    let rates = cx.new(|cx| TextField::new("gallery-ff-rates", window, cx).default_value("feature/rates").validation(Validation::Success));
    page.demo("Validation", move |_, _| {
        row()
            .child(
                col(360.).child(
                    FormField::new()
                        .label("Branch name")
                        .message("A branch with this name already exists")
                        .validation(Validation::Error)
                        .required(true)
                        .child(branch.clone()),
                ),
            )
            .child(
                col(360.).child(
                    FormField::new().label("Branch name").message("Name is available").validation(Validation::Success).child(rates.clone()),
                ),
            )
    });
    let name = cx.new(|cx| TextField::new("gallery-ff-name", window, cx).default_value("Billing service"));
    let warning =
        cx.new(|cx| TextField::new("gallery-ff-warning", window, cx).default_value("Feature/Rate-Table").validation(Validation::Warning));
    page.demo("Horizontal · warning", move |_, _| {
        row()
            .child(col(380.).child(FormField::new().label("Display name").hint("Shown in the sidebar").horizontal().child(name.clone())))
            .child(
                col(360.).child(
                    FormField::new()
                        .label("Branch name")
                        .message("Branch names are usually lowercase")
                        .validation(Validation::Warning)
                        .child(warning.clone()),
                ),
            )
    });
}

fn inline_and_shortcuts(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Inline edit", Some("Click or Enter to edit; Enter or blur commits, Escape cancels."));
    let renamed = echo("Edit a value", cx);
    let edits = [("Branch", "feature/rate-table"), ("Run configuration", "InvoiceServiceTest"), ("Scratch file", "")].map(|(label, value)| {
        let renamed = renamed.clone();
        let edit = cx.new(|cx| {
            InlineEdit::new(gpui::ElementId::Name(format!("gallery-inline-{label}").into()), window, cx)
                .default_value(value)
                .on_change(move |value, _, cx| say(&renamed, format!("{label}: {value}"), cx))
        });
        (label, edit)
    });
    let disabled = cx.new(|cx| InlineEdit::new("gallery-inline-disabled", window, cx).default_value("release/2.4").disabled(true));
    page.demo("Default · disabled", move |_, cx| {
        let theme = cx.theme();
        let line = |label: &'static str, edit: AnyEdit| {
            div().flex().flex_row().items_center().gap(px(12.)).child(Text::new(label).size(TextSize::Sm).color(theme.color.fg_muted)).child(edit)
        };
        row()
            .children(edits.iter().map(|(label, edit)| line(label, edit.clone())))
            .child(line("Release", disabled.clone()))
            .child(renamed.clone())
    });

    page.heading("Shortcut input", Some("Focus to record: held modifiers show live, Backspace clears, Escape stops."));
    let recorded = echo("Record a shortcut", cx);
    let shortcuts = [("Find action", &["⌘", "⇧", "A"][..]), ("Run tests", &["⌃", "R"][..]), ("Toggle terminal", &[][..])].map(|(label, keys)| {
        let recorded = recorded.clone();
        let input = cx.new(|cx| {
            ShortcutInput::new(gpui::ElementId::Name(format!("gallery-shortcut-{label}").into()), window, cx)
                .default_value(keys.iter().copied())
                .on_change(move |keys, _, cx| say(&recorded, format!("{label}: {}", keys.join("")), cx))
        });
        (label, input)
    });
    let states = [
        cx.new(|cx| ShortcutInput::new("gallery-shortcut-conflict", window, cx).default_value(["⌘", "S"]).validation(Validation::Error)),
        cx.new(|cx| ShortcutInput::new("gallery-shortcut-disabled", window, cx).default_value(["⌘", "Q"]).disabled(true)),
    ];
    page.demo("Record · conflict · disabled", move |_, cx| {
        let fg = cx.theme().color.fg;
        let line = |label: &'static str, input: Entity<ShortcutInput>| {
            div().flex().flex_row().items_center().justify_between().gap(px(12.)).w(px(340.)).child(Text::new(label).size(TextSize::Sm).color(fg)).child(input)
        };
        row()
            .child(col(340.).children(shortcuts.iter().map(|(label, input)| line(label, input.clone()))))
            .child(col(340.).child(line("Conflict", states[0].clone())).child(line("Disabled", states[1].clone())))
            .child(recorded.clone())
    });
}

type AnyEdit = Entity<InlineEdit>;
