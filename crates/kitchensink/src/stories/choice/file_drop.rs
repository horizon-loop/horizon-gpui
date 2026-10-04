//! Web preview stories `FileDrop/*` (`horizon-ui/.design-sync/previews/FileDrop.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_choice::prelude::*;
use horizon_core::prelude::*;

/// Web: `display: flex; flex-direction: column; gap: 12; padding: 16; width: 420`.
fn col() -> Div {
    div().flex().flex_col().gap(px(12.)).p(px(16.)).w(px(420.))
}

fn drop(id: &'static str, title: &'static str, hint: &'static str) -> FileDrop {
    FileDrop::new(id).title(title).hint(hint)
}

fn add_context() -> FileDrop {
    drop("add", "Drop files to add context", "or click to browse · up to 20 MB")
}

fn uploading() -> FileDrop {
    drop("uploading", "Uploading spec.pdf", "62% of 4.1 MB").status(FileDropStatus::Uploading).progress(62.)
}

fn failed() -> FileDrop {
    drop("error", "Could not upload spec.pdf", "File is over 20 MB").status(FileDropStatus::Error)
}

pub const DEFAULT: Story = Story {
    component: "FileDrop",
    story: "Default",
    width: 420.,
    height: 146.,
    build: |_, _| element_fn(|_, _| col().child(add_context())),
};

pub const INTERACTION: Story = Story {
    component: "FileDrop",
    story: "Interaction",
    width: 420.,
    height: 272.,
    build: |_, _| {
        element_fn(|_, _| {
            col()
                .child(drop("dragging", "Release to add files", "PDF, Markdown or source files").status(FileDropStatus::Dragging))
                .child(drop("disabled", "Uploads are paused", "Workspace storage is read-only").disabled(true))
        })
    },
};

pub const PROGRESS: Story = Story {
    component: "FileDrop",
    story: "Progress",
    width: 420.,
    height: 398.,
    build: |_, _| {
        element_fn(|_, _| {
            col()
                .child(uploading())
                .child(drop("done", "spec.pdf added", "Ready for Apollo to read").status(FileDropStatus::Done))
                .child(failed())
        })
    },
};

/// The web story paints its own dark canvas; compare it with `--theme dark` only.
pub const DARK_THEME: Story = Story {
    component: "FileDrop",
    story: "DarkTheme",
    width: 420.,
    height: 398.,
    build: |_, _| element_fn(|_, cx| col().bg(cx.theme().color.canvas).child(add_context()).child(uploading()).child(failed())),
};
