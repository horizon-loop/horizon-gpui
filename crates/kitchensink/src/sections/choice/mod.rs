//! Gallery section for `horizon-choice` (cargo feature `choice`): every choice control in its realistic states.
//! Owned by the choice slice; see `crate::registry`. One page, one short row per demo (the page is a virtualized
//! list); live demos are small entities created once in the builder.

use crate::registry::{Page, Section};
use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};
use horizon_choice::prelude::*;
use horizon_core::Size;
use horizon_core::components::Orientation;
use horizon_core::prelude::*;
use std::path::PathBuf;

pub const SECTIONS: &[Section] = &[Section { id: "choice", title: "Choice", build: choice }];

/// A wrapping row of demos.
fn row() -> Div {
    div().flex().flex_wrap().items_start().gap(px(24.))
}

fn choice(page: &mut Page, _window: &mut Window, cx: &mut App) {
    radios(page, cx);
    switches(page, cx);
    sliders(page, cx);
    swatches(page, cx);
    file_drops(page, cx);
}

/// Controlled radio groups: the demo owns the values.
struct Radios {
    strategy: SharedString,
    layout: SharedString,
}

impl Render for Radios {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let strategy = RadioGroup::new("strategy")
            .aria_label("Merge strategy")
            .value(Some(self.strategy.clone()))
            .children([
                Radio::new("merge").label("Merge").description("Keep every commit and add a merge commit"),
                Radio::new("rebase").label("Rebase").description("Replay commits on top of the target branch"),
                Radio::new("squash").label("Squash and merge").description("Combine all commits into one"),
            ])
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.strategy = value.clone();
                cx.notify();
            }));
        let layout = RadioGroup::new("layout")
            .aria_label("Layout")
            .orientation(Orientation::Horizontal)
            .value(Some(self.layout.clone()))
            .children([
                Radio::new("tabs").label("Tabs"),
                Radio::new("split").label("Split"),
                Radio::new("stacked").label("Stacked").disabled(true),
                Radio::new("floating").label("Floating"),
            ])
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.layout = value.clone();
                cx.notify();
            }));
        row().gap(px(48.)).child(strategy).child(layout)
    }
}

fn radios(page: &mut Page, cx: &mut App) {
    page.heading(
        "Radio and RadioGroup",
        Some("Controlled. Tab reaches the selected radio; arrows move and select, skipping disabled ones."),
    );
    let live = cx.new(|_| Radios { strategy: "rebase".into(), layout: "split".into() });
    page.demo("Live (vertical with descriptions, horizontal)", move |_, _| live.clone());
    page.demo("Static states", |_, _| {
        RadioGroup::new("radio-states").orientation(Orientation::Horizontal).value(Some("focused")).children([
            Radio::new("focused").label("Focused").state(ControlState::Focused),
            Radio::new("hover").label("Hover").state(ControlState::Hover),
            Radio::new("pressed").label("Pressed").state(ControlState::Pressed),
            Radio::new("disabled").label("Disabled").disabled(true),
        ])
    });
    page.demo("Disabled group", |_, _| {
        RadioGroup::new("radio-disabled")
            .orientation(Orientation::Horizontal)
            .disabled(true)
            .value(Some("merge"))
            .children([Radio::new("merge").label("Merge"), Radio::new("rebase").label("Rebase")])
    });
}

/// Controlled switches.
struct Switches {
    values: [bool; 4],
}

impl Render for Switches {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const ITEMS: [(&str, Size); 4] =
            [("Auto-save", Size::Md), ("Power save mode", Size::Md), ("Compact", Size::Sm), ("Sync settings", Size::Sm)];
        row().items_center().children(ITEMS.into_iter().enumerate().map(|(i, (label, size))| {
            Switch::new(("switch", i)).label(label).size(size).checked(self.values[i]).on_change(cx.listener(
                move |this, next: &bool, _, cx| {
                    this.values[i] = *next;
                    cx.notify();
                },
            ))
        }))
    }
}

fn switches(page: &mut Page, cx: &mut App) {
    page.heading("Switch", Some("Controlled; the thumb springs in an isolated view (no frames once it settles)."));
    let live = cx.new(|_| Switches { values: [false, true, true, false] });
    page.demo("Live", move |_, _| live.clone());
    page.demo("Static states", |_, _| {
        row()
            .items_center()
            .child(Switch::new("sw-hover").label("Hover").state(ControlState::Hover))
            .child(Switch::new("sw-hover-on").label("Hover on").checked(true).state(ControlState::Hover))
            .child(Switch::new("sw-focused").label("Focused").checked(true).state(ControlState::Focused))
            .child(Switch::new("sw-pressed").label("Pressed").state(ControlState::Pressed))
            .child(Switch::new("sw-disabled").label("Disabled").disabled(true))
            .child(Switch::new("sw-disabled-on").label("Disabled on").checked(true).disabled(true))
    });
}

/// A labelled column of sliders at a fixed width.
fn slider_column(sliders: Vec<Entity<Slider>>) -> Div {
    div().flex().flex_col().gap(px(24.)).w(px(340.)).children(sliders)
}

fn int(v: f32) -> SharedString {
    format!("{v:.0}").into()
}

fn sliders(page: &mut Page, cx: &mut App) {
    page.heading(
        "Slider",
        Some("Drag, press the track, or focus a thumb and use the arrows (PageUp/PageDown or Shift for ten steps)."),
    );
    let single = vec![
        cx.new(|cx| Slider::new(cx).aria_label("Temperature").value([0.7])),
        cx.new(|cx| Slider::new(cx).aria_label("Context budget").tone(SliderTone::Ai).value([1.2])),
    ];
    let ranged = vec![
        cx.new(|cx| Slider::new(cx).aria_label("Coverage").value([20., 80.]).min(0.).max(100.).step(1.).format(int)),
        cx.new(|cx| {
            Slider::new(cx)
                .aria_label("Steps")
                .value([50.])
                .min(0.)
                .max(100.)
                .step(25.)
                .marks([0., 25., 50., 75., 100.])
                .format(int)
        }),
    ];
    let states = vec![
        cx.new(|cx| Slider::new(cx).aria_label("Pressed").state(ControlState::Pressed).value([1.0])),
        cx.new(|cx| Slider::new(cx).aria_label("Disabled").disabled(true).value([0.4])),
    ];
    page.demo("Accent and AI", move |_, _| slider_column(single.clone()));
    page.demo("Range and marks", move |_, _| slider_column(ranged.clone()));
    page.demo("Static pressed, disabled", move |_, _| slider_column(states.clone()).pt(px(24.)));
}

/// Controlled colour picker.
struct Swatches {
    value: Option<CatColor>,
}

impl Render for Swatches {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ColorSwatchPicker::new("label-colour").aria_label("Label colour").value(self.value).on_change(cx.listener(
            |this, color: &CatColor, _, cx| {
                this.value = Some(*color);
                cx.notify();
            },
        ))
    }
}

fn swatches(page: &mut Page, cx: &mut App) {
    page.heading("ColorSwatchPicker", Some("Categorical colours; arrows move and select."));
    let live = cx.new(|_| Swatches { value: Some(CatColor::Cat3) });
    page.demo("Live", move |_, _| live.clone());
    page.demo("Static states (focused, hover, pressed, disabled)", |_, _| {
        let picker = |id: &'static str, value| {
            ColorSwatchPicker::new(id).value(Some(value)).colors([CatColor::Cat1, CatColor::Cat3, CatColor::Cat5, CatColor::Cat6])
        };
        row()
            .child(picker("cs-focused", CatColor::Cat5).state(ControlState::Focused))
            .child(picker("cs-hover", CatColor::Cat6).state(ControlState::Hover))
            .child(picker("cs-pressed", CatColor::Cat3).state(ControlState::Pressed))
            .child(picker("cs-disabled", CatColor::Cat1).disabled(true))
    });
}

/// A live drop zone: lists what was dropped or picked.
struct Drops {
    files: Vec<PathBuf>,
}

impl Render for Drops {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint: SharedString = match self.files.as_slice() {
            [] => "or click to browse · drop from Finder".into(),
            files => {
                let names: Vec<_> =
                    files.iter().filter_map(|path| path.file_name()).map(|name| name.to_string_lossy()).collect();
                format!("Last: {}", names.join(", ")).into()
            }
        };
        div().w(px(420.)).child(
            FileDrop::new("drop-live").title("Drop files to add context").hint(hint).multiple(true).on_files(
                cx.listener(|this, paths: &[PathBuf], _, cx| {
                    this.files = paths.to_vec();
                    cx.notify();
                }),
            ),
        )
    }
}

fn file_drops(page: &mut Page, cx: &mut App) {
    page.heading("FileDrop", Some("Drop files from Finder or press to browse; the owner drives the status."));
    let live = cx.new(|_| Drops { files: Vec::new() });
    page.demo("Live", move |_, _| live.clone());
    page.demo("Dragging (static) and disabled", |_, _| {
        row()
            .child(div().w(px(420.)).child(
                FileDrop::new("fd-dragging")
                    .title("Release to add files")
                    .hint("PDF, Markdown or source files")
                    .status(FileDropStatus::Dragging),
            ))
            .child(div().w(px(420.)).child(
                FileDrop::new("fd-disabled").title("Uploads are paused").hint("Workspace storage is read-only").disabled(true),
            ))
    });
    page.demo("Uploading, done, error", |_, _| {
        row()
            .child(div().w(px(300.)).child(
                FileDrop::new("fd-uploading")
                    .title("Uploading spec.pdf")
                    .hint("62% of 4.1 MB")
                    .status(FileDropStatus::Uploading)
                    .progress(62.),
            ))
            .child(div().w(px(300.)).child(
                FileDrop::new("fd-done").title("spec.pdf added").hint("Ready for Apollo to read").status(FileDropStatus::Done),
            ))
            .child(div().w(px(300.)).child(
                FileDrop::new("fd-error")
                    .title("Could not upload spec.pdf")
                    .hint("File is over 20 MB")
                    .status(FileDropStatus::Error),
            ))
    });
}
