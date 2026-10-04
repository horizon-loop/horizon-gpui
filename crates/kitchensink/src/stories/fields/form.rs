//! Web preview stories `FormField/*`, `InlineEdit/*`, `ShortcutInput/*`.

use super::{col, dark_col};
use crate::registry::{Story, element_fn};
use gpui::{AppContext, Div, Entity, ParentElement, SharedString, Styled, Window, div, px};
use horizon_core::prelude::*;
use horizon_fields::prelude::*;

fn field(id: &'static str, value: &'static str, validation: Validation, window: &mut Window, cx: &mut gpui::App) -> Entity<TextField> {
    cx.new(|cx| TextField::new(id, window, cx).default_value(value).validation(validation))
}

// FormField -----------------------------------------------------------------------------------------------------

pub const FORM_FIELD_VALIDATION: Story = Story {
    component: "FormField",
    story: "Validation",
    width: 380.,
    height: 384.,
    build: |window, cx| {
        let fields = [
            field("plain", "feature/rate-table", Validation::None, window, cx),
            field("error", "main", Validation::Error, window, cx),
            field("warning", "Feature/Rate-Table", Validation::Warning, window, cx),
            field("success", "feature/rates", Validation::Success, window, cx),
        ];
        element_fn(move |_, _| {
            let [plain, error, warning, success] = fields.clone();
            col(16., 380.)
                .child(FormField::new().label("Branch name").message("Used as the git branch name").child(plain))
                .child(
                    FormField::new()
                        .label("Branch name")
                        .message("A branch with this name already exists")
                        .validation(Validation::Error)
                        .required(true)
                        .child(error),
                )
                .child(
                    FormField::new()
                        .label("Branch name")
                        .message("Branch names are usually lowercase")
                        .validation(Validation::Warning)
                        .child(warning),
                )
                .child(
                    FormField::new()
                        .label("Branch name")
                        .message("Name is available")
                        .validation(Validation::Success)
                        .child(success),
                )
        })
    },
};

pub const FORM_FIELD_HORIZONTAL: Story = Story {
    component: "FormField",
    story: "Horizontal",
    width: 380.,
    height: 122.,
    build: |window, cx| {
        let name = field("display-name", "Billing service", Validation::None, window, cx);
        let runtime = cx.new(|cx| {
            Select::new("runtime", cx)
                .options([
                    SelectOption::new("runtime-21", "Runtime 21 · LTS"),
                    SelectOption::new("runtime-17", "Runtime 17 · LTS"),
                ])
                .default_value("runtime-21")
        });
        element_fn(move |_, _| {
            col(16., 380.)
                .child(FormField::new().label("Display name").hint("Shown in the sidebar").horizontal().child(name.clone()))
                .child(FormField::new().label("Runtime").horizontal().child(runtime.clone()))
        })
    },
};

/// Needs `Switch` from the choice slice, so it exists only with the `choice` feature too
/// (`KS_FEATURES=fields,choice`).
#[cfg(feature = "choice")]
pub const FORM_FIELD_WITH_OTHER_CONTROLS: Story = Story {
    component: "FormField",
    story: "WithOtherControls",
    width: 380.,
    height: 204.,
    build: |window, cx| {
        let message = cx.new(|cx| {
            TextArea::new("commit", window, cx)
                .default_value("Refactor InvoiceService to use RateTable\n\nMoves rate lookup out of the service layer.")
        });
        let notify = cx.new(|_| true);
        element_fn(move |_, cx| {
            let checked = *notify.read(cx);
            let state = notify.clone();
            col(16., 380.)
                .child(
                    FormField::new()
                        .label("Commit message")
                        .hint("First line becomes the summary")
                        .required(true)
                        .child(message.clone()),
                )
                .child(
                    FormField::new().label("Notifications").child(
                        horizon_choice::Switch::new("notify").checked(checked).label("Notify when the build finishes").on_change(
                            move |next, _, cx| {
                                state.update(cx, |value, cx| {
                                    *value = *next;
                                    cx.notify();
                                })
                            },
                        ),
                    ),
                )
        })
    },
};

pub const FORM_FIELD_DARK: Story = Story {
    component: "FormField",
    story: "DarkTheme",
    width: 380.,
    height: 256.,
    build: |window, cx| {
        let fields = [
            field("error", "main", Validation::Error, window, cx),
            field("success", "feature/rates", Validation::Success, window, cx),
            field("display-name", "Billing service", Validation::None, window, cx),
        ];
        element_fn(move |_, cx| {
            let [error, success, name] = fields.clone();
            dark_col(16., 380., cx)
                .child(
                    FormField::new()
                        .label("Branch name")
                        .message("A branch with this name already exists")
                        .validation(Validation::Error)
                        .required(true)
                        .child(error),
                )
                .child(FormField::new().label("Branch name").message("Name is available").validation(Validation::Success).child(success))
                .child(FormField::new().label("Display name").hint("Shown in the sidebar").horizontal().child(name))
        })
    },
};

// InlineEdit ----------------------------------------------------------------------------------------------------

/// Web `flex items-center gap-3 text-hz-sm text-hz-fg-muted`.
fn line(label: &'static str, edit: Entity<InlineEdit>, cx: &gpui::App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.))
        .text_size(px(theme.text.sm.size))
        .line_height(px(theme.text.sm.line_height))
        .text_color(theme.color.fg_muted)
        .child(SharedString::from(label))
        .child(edit)
}

fn edits(
    specs: [(&'static str, &'static str, Option<ControlState>, bool); 3],
    window: &mut Window,
    cx: &mut gpui::App,
) -> [Entity<InlineEdit>; 3] {
    specs.map(|(id, value, state, disabled)| {
        cx.new(|cx| {
            let edit = InlineEdit::new(id, window, cx).default_value(value).disabled(disabled);
            match state {
                Some(state) => edit.state(state),
                None => edit,
            }
        })
    })
}

pub const INLINE_EDIT_DEFAULT: Story = Story {
    component: "InlineEdit",
    story: "Default",
    width: 360.,
    height: 138.,
    build: |window, cx| {
        let edits = edits(
            [("branch", "feature/rate-table", None, false), ("run-config", "InvoiceServiceTest", None, false), ("scratch", "", None, false)],
            window,
            cx,
        );
        element_fn(move |_, cx| {
            let [branch, run, scratch] = edits.clone();
            col(14., 360.)
                .child(line("Branch", branch, cx))
                .child(line("Run configuration", run, cx))
                .child(line("Scratch file", scratch, cx))
        })
    },
};

pub const INLINE_EDIT_STATES: Story = Story {
    component: "InlineEdit",
    story: "States",
    width: 360.,
    height: 138.,
    build: |window, cx| {
        let edits = edits(
            [
                ("hover", "feature/rate-table", Some(ControlState::Hover), false),
                ("focused", "InvoiceServiceTest", Some(ControlState::Focused), false),
                ("disabled", "release/2.4", None, true),
            ],
            window,
            cx,
        );
        element_fn(move |_, cx| {
            let [hover, focused, disabled] = edits.clone();
            col(14., 360.).child(line("Hover", hover, cx)).child(line("Focused", focused, cx)).child(line("Disabled", disabled, cx))
        })
    },
};

pub const INLINE_EDIT_DARK: Story = Story {
    component: "InlineEdit",
    story: "DarkTheme",
    width: 360.,
    height: 138.,
    build: |window, cx| {
        let edits = edits(
            [
                ("branch", "feature/rate-table", None, false),
                ("run-config", "InvoiceServiceTest", None, false),
                ("focused", "release/2.4", Some(ControlState::Focused), false),
            ],
            window,
            cx,
        );
        element_fn(move |_, cx| {
            let [branch, run, focused] = edits.clone();
            dark_col(14., 360., cx)
                .child(line("Branch", branch, cx))
                .child(line("Run configuration", run, cx))
                .child(line("Focused", focused, cx))
        })
    },
};

// ShortcutInput -------------------------------------------------------------------------------------------------

/// Web `flex items-center justify-between gap-3 text-hz-sm text-hz-fg`.
fn shortcut_row(label: &'static str, input: Entity<ShortcutInput>, cx: &gpui::App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .text_size(px(theme.text.sm.size))
        .line_height(px(theme.text.sm.line_height))
        .text_color(theme.color.fg)
        .child(SharedString::from(label))
        .child(input)
}

type ShortcutSpec = (&'static str, &'static [&'static str], Option<ControlState>, Validation, bool);

fn shortcuts<const N: usize>(specs: [ShortcutSpec; N], window: &mut Window, cx: &mut gpui::App) -> [Entity<ShortcutInput>; N] {
    specs.map(|(id, keys, state, validation, disabled)| {
        cx.new(|cx| {
            let input =
                ShortcutInput::new(id, window, cx).default_value(keys.iter().copied()).validation(validation).disabled(disabled);
            match state {
                Some(state) => input.state(state),
                None => input,
            }
        })
    })
}

pub const SHORTCUT_DEFAULT: Story = Story {
    component: "ShortcutInput",
    story: "Default",
    width: 380.,
    height: 204.,
    build: |window, cx| {
        let inputs = shortcuts(
            [
                ("find-action", &["⌘", "⇧", "A"], None, Validation::None, false),
                ("run-tests", &["⌃", "R"], None, Validation::None, false),
                ("ask-apollo", &["⌘", "J"], None, Validation::None, false),
                ("toggle-terminal", &[], None, Validation::None, false),
            ],
            window,
            cx,
        );
        element_fn(move |_, cx| {
            let [find, run, ask, terminal] = inputs.clone();
            col(12., 380.)
                .child(shortcut_row("Find action", find, cx))
                .child(shortcut_row("Run tests", run, cx))
                .child(shortcut_row("Ask Apollo", ask, cx))
                .child(shortcut_row("Toggle terminal", terminal, cx))
        })
    },
};

pub const SHORTCUT_STATES: Story = Story {
    component: "ShortcutInput",
    story: "States",
    width: 380.,
    height: 158.,
    build: |window, cx| {
        let inputs = shortcuts(
            [
                ("focused", &["⌘", "⇧", "P"], Some(ControlState::Focused), Validation::None, false),
                ("conflict", &["⌘", "S"], None, Validation::Error, false),
                ("disabled", &["⌘", "Q"], None, Validation::None, true),
            ],
            window,
            cx,
        );
        element_fn(move |_, cx| {
            let [focused, conflict, disabled] = inputs.clone();
            col(12., 380.)
                .child(shortcut_row("Focused", focused, cx))
                .child(shortcut_row("Conflict", conflict, cx))
                .child(shortcut_row("Disabled", disabled, cx))
        })
    },
};

pub const SHORTCUT_DARK: Story = Story {
    component: "ShortcutInput",
    story: "DarkTheme",
    width: 380.,
    height: 158.,
    build: |window, cx| {
        let inputs = shortcuts(
            [
                ("find-action", &["⌘", "⇧", "A"], None, Validation::None, false),
                ("run-tests", &["⌃", "R"], None, Validation::None, false),
                ("toggle-terminal", &[], None, Validation::None, false),
            ],
            window,
            cx,
        );
        element_fn(move |_, cx| {
            let [find, run, terminal] = inputs.clone();
            dark_col(12., 380., cx)
                .child(shortcut_row("Find action", find, cx))
                .child(shortcut_row("Run tests", run, cx))
                .child(shortcut_row("Toggle terminal", terminal, cx))
        })
    },
};
