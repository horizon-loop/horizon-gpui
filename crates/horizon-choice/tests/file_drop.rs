//! FileDrop behaviour: files dropped from the OS reach `on_files` (filtered by `accept`, one unless `multiple`);
//! pressing the zone (click, Enter, Space) opens the system picker and reports the picked paths; disabled and
//! uploading zones ignore drops and presses.

mod common;

use common::{click, press, tab, window};
use gpui::{
    Context, ExternalPaths, FileDropEvent, IntoElement, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px,
};
use horizon_choice::prelude::*;
use std::path::PathBuf;

struct Host {
    status: FileDropStatus,
    disabled: bool,
    multiple: bool,
    received: Vec<Vec<PathBuf>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(400.)).child(
            FileDrop::new("drop")
                .title("Drop files")
                .hint("or click to browse")
                .accept(".pdf, .md")
                .multiple(self.multiple)
                .status(self.status)
                .disabled(self.disabled)
                .on_files(cx.listener(|host, paths: &[PathBuf], _, cx| {
                    host.received.push(paths.to_vec());
                    cx.notify();
                })),
        )
    }
}

fn host(status: FileDropStatus, disabled: bool, multiple: bool) -> impl FnOnce() -> Host {
    move || Host { status, disabled, multiple, received: Vec::new() }
}

const ZONE: (f32, f32) = (200., 40.);

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| PathBuf::from(format!("/tmp/{name}"))).collect()
}

fn drop_files(cx: &mut VisualTestContext, names: &[&str]) {
    let position = point(px(ZONE.0), px(ZONE.1));
    cx.simulate_event(FileDropEvent::Entered { position, paths: ExternalPaths(paths(names).into_iter().collect()) });
    cx.simulate_event(FileDropEvent::Pending { position });
    cx.simulate_event(FileDropEvent::Submit { position });
    cx.run_until_parked();
}

fn received(host: &gpui::Entity<Host>, cx: &mut VisualTestContext) -> Vec<Vec<PathBuf>> {
    host.read_with(cx, |host, _| host.received.clone())
}

#[gpui::test]
fn dropped_files_are_filtered_by_accept_and_limited_to_one(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(FileDropStatus::Idle, false, false));
    drop_files(cx, &["image.png", "spec.pdf", "notes.MD"]);
    drop_files(cx, &["image.png"]);
    assert_eq!(received(&host, cx), [paths(&["spec.pdf"])], "nothing accepted, nothing reported");
}

#[gpui::test]
fn multiple_reports_every_accepted_file(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(FileDropStatus::Idle, false, true));
    drop_files(cx, &["image.png", "spec.pdf", "notes.MD"]);
    assert_eq!(received(&host, cx), [paths(&["spec.pdf", "notes.MD"])]);
}

#[gpui::test]
fn pressing_opens_the_picker_and_reports_the_picked_files(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(FileDropStatus::Idle, false, false));
    click(cx, ZONE);
    assert!(cx.did_prompt_for_paths(), "a click opens the picker");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.multiple);
        Some(paths(&["readme.md"]))
    });
    cx.run_until_parked();
    tab(cx);
    press(cx, "enter");
    assert!(cx.did_prompt_for_paths(), "Enter on the focused zone opens the picker");
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert_eq!(received(&host, cx), [paths(&["readme.md"])], "a cancelled pick reports nothing");
}

#[gpui::test]
fn disabled_and_uploading_zones_ignore_drops_and_presses(cx: &mut TestAppContext) {
    for (status, disabled) in [(FileDropStatus::Idle, true), (FileDropStatus::Uploading, false)] {
        let (host, cx) = window(cx, host(status, disabled, false));
        drop_files(cx, &["spec.pdf"]);
        click(cx, ZONE);
        assert!(!cx.did_prompt_for_paths());
        assert!(received(&host, cx).is_empty());
    }
}
