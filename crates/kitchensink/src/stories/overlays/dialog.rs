//! Web preview stories `Dialog/*` (`horizon-ui/.design-sync/previews/Dialog.tsx`): modal, shot in a
//! 1280 x 900 window (see `mod.rs`).

use super::{VIEWPORT, behind, settled, stage};
use crate::registry::{Story, element_fn};
use gpui::{IntoElement, ParentElement, Styled, div, px};
use horizon_core::components::text::web_text;
use horizon_core::prelude::*;
use horizon_overlays::prelude::*;

/// Web footer: `Cancel` (ghost) and a primary/danger action, both closing the dialog.
fn footer(dialog: &DialogHandle, action: &'static str, variant: ButtonVariant) -> impl IntoElement + use<> {
    let (cancel, ok) = (dialog.clone(), dialog.clone());
    div()
        .flex()
        .gap(px(8.))
        .child(Button::new("cancel", "Cancel").variant(ButtonVariant::Ghost).on_click(move |_, window, cx| cancel.close(window, cx)))
        .child(Button::new("action", action).variant(variant).on_click(move |_, window, cx| ok.close(window, cx)))
}

#[cfg(feature = "fields")]
fn rename_file(window: &mut gpui::Window, cx: &mut gpui::App) -> crate::registry::ElementFn {
    use gpui::{AppContext, Focusable};
    use horizon_fields::prelude::*;
    settled(cx);
    let field = cx.new(|cx| TextField::new("new-name", window, cx).default_value("invoice-service.ts"));
    let focus = field.read(cx).focus_handle(cx);
    element_fn(move |_, cx| {
        let field = field.clone();
        stage(600., cx).child(behind("Workspace content behind the dialog", cx)).child(
            Dialog::new("rename-file")
                .default_open(true)
                .title("Rename file")
                .description("Update references in 4 files.")
                .initial_focus(&focus)
                .body(move |_, _, _| FormField::new().label("New name").child(field.clone()))
                .footer(|dialog, _, _| footer(dialog, "Rename", ButtonVariant::Primary)),
        )
    })
}

#[cfg(feature = "fields")]
pub const RENAME_FILE: Story =
    Story { component: "Dialog", story: "RenameFile", width: VIEWPORT.0, height: VIEWPORT.1, build: rename_file };

pub const DESTRUCTIVE_NOT_DISMISSIBLE: Story = Story {
    component: "Dialog",
    story: "DestructiveNotDismissible",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| {
            stage(600., cx).child(behind("Workspace content behind the dialog", cx)).child(
                Dialog::new("delete-files")
                    .default_open(true)
                    .size(DialogSize::Sm)
                    .dismissible(false)
                    .title("Delete 12 files?")
                    .description("This removes them from the working tree.")
                    // Web: a `text-hz-base` span in the body's `text-hz-md` block, so 13px text in 20px lines.
                    .body(|_, _, cx| {
                        div()
                            .text_size(px(cx.theme().text.base.size))
                            .line_height(px(cx.theme().text.md.line_height))
                            .text_color(cx.theme().color.fg_muted)
                            .child(web_text("Not dismissible: no close button; Escape and outside clicks are ignored."))
                    })
                    .footer(|dialog, _, _| footer(dialog, "Delete", ButtonVariant::Danger)),
            )
        })
    },
};

#[cfg(all(feature = "fields", feature = "choice"))]
pub const LARGE_FORM: Story = Story {
    component: "Dialog",
    story: "LargeForm",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |window, cx| {
        use gpui::{AppContext, Focusable};
        use horizon_choice::prelude::*;
        use horizon_fields::prelude::*;
        settled(cx);
        let name = cx.new(|cx| TextField::new("run-name", window, cx).default_value("October invoices · EU"));
        let version = cx.new(|cx| TextField::new("rate-version", window, cx).default_value("rate-table-2026.10"));
        let focus = name.read(cx).focus_handle(cx);
        element_fn(move |_, cx| {
            let (name, version) = (name.clone(), version.clone());
            stage(600., cx).child(behind("Workspace content behind the dialog", cx)).child(
                Dialog::new("billing-run")
                    .default_open(true)
                    .size(DialogSize::Lg)
                    .title("New billing run")
                    .description("Apollo prepares invoices from the current rate table.")
                    .initial_focus(&focus)
                    .body(move |_, _, _| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(16.))
                            .child(FormField::new().label("Run name").child(name.clone()))
                            .child(FormField::new().label("Rate table version").child(version.clone()))
                            .child(Switch::new("email").checked(true).label("Email customers when invoices are ready"))
                    })
                    .footer(|dialog, _, _| footer(dialog, "Start run", ButtonVariant::Primary)),
            )
        })
    },
};

#[cfg(feature = "fields")]
pub const DARK_THEME: Story =
    Story { component: "Dialog", story: "DarkTheme", width: VIEWPORT.0, height: VIEWPORT.1, build: rename_file };
