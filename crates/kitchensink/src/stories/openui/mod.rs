//! OpenUI Lang messages as fixed-size stories, for headless shots (`kitchensink shot OpenUI/<Fixture> out.png`): the
//! HorizonUI fixtures (horizon-ui `openui/fixtures/program`, copied in `horizon-openui/fixtures`), each the OpenUI
//! Lang program of the A2UI fixture of the same name, drawn by `horizon-openui` with the renderers of the `A2UI/`
//! stories, in the same frame: the web fixture page's 760px column with 24px padding (the contact form 560 and 16,
//! as `A2UI/ContactForm`). horizon-ui's `a2ui-parity.py --format openui` scores them against those.
//! `OpenUI/RunSummaryStreamed` feeds the run summary chunk by chunk (its `mid-bracket` streaming case) before the
//! stream ends.

use std::rc::Rc;

use gpui::{App, AppContext, Entity, ParentElement, Styled, Window};
use horizon_openui::{ActionEvent, OpenUiHost, OpenUiSession, OpenUiSurface};

use crate::registry::{Story, element_fn};

/// The web fixture page's column width (`packages/a2ui/preview/main.tsx`, `maxWidth: 760, padding: 24`).
const FIXTURE_WIDTH: f32 = 760.;

macro_rules! program {
    ($dir:literal) => {
        include_str!(concat!("../../../../horizon-openui/fixtures/fixtures/program/", $dir, "/input.oui"))
    };
}

const STREAMED: &str =
    include_str!("../../../../horizon-openui/fixtures/fixtures/streaming/018-run-summary-mid-bracket/chunks.json");

/// Prints what the surface would send to the assistant.
struct StderrHost;

impl OpenUiHost for StderrHost {
    fn action(&self, event: ActionEvent, _: &mut App) {
        eprintln!("openui → host: {}", event.to_json());
    }
}

fn session(cx: &mut App) -> Entity<OpenUiSession> {
    cx.new(|_| OpenUiSession::new(horizon_openui::library()).with_host(Rc::new(StderrHost)))
}

/// A surface that has drawn `program` whole.
pub fn surface(program: &str, cx: &mut App) -> Entity<OpenUiSurface> {
    let session = session(cx);
    session.update(cx, |session, cx| session.update(program, false, cx));
    cx.new(|cx| OpenUiSurface::new(session, cx))
}

/// A surface fed `chunks` (a JSON list of strings) one at a time, then the end of the stream.
fn streamed(chunks: &str, cx: &mut App) -> Entity<OpenUiSurface> {
    let session = session(cx);
    let chunks: Vec<String> = horizon_a2ui::serde_json::from_str(chunks).unwrap_or_default();
    session.update(cx, |session, cx| {
        for chunk in &chunks {
            session.append(chunk, cx);
        }
        session.finish(cx);
    });
    cx.new(|cx| OpenUiSurface::new(session, cx))
}

macro_rules! fixture {
    ($story:literal, $dir:literal, $height:literal) => {
        Story {
            component: "OpenUI",
            story: $story,
            width: FIXTURE_WIDTH,
            height: $height,
            build: |_: &mut Window, cx: &mut App| {
                let surface = surface(program!($dir), cx);
                element_fn(move |_, _| gpui::div().p(gpui::px(24.)).child(surface.clone()))
            },
        }
    };
}

pub const STORIES: &[Story] = &[
    Story {
        component: "OpenUI",
        story: "ContactForm",
        width: 560.,
        height: 720.,
        build: |_, cx| {
            let surface = surface(program!("009-contact-form"), cx);
            element_fn(move |_, _| gpui::div().p(gpui::px(16.)).child(surface.clone()))
        },
    },
    fixture!("ApprovalCard", "001-approval-card", 720.),
    fixture!("RunSummary", "006-run-summary", 900.),
    fixture!("SettingsForm", "007-settings-form", 900.),
    fixture!("DiffReview", "003-diff-review", 1000.),
    fixture!("Blueprint", "002-blueprint", 640.),
    fixture!("Question", "004-question", 760.),
    fixture!("ReviewFinding", "005-review-finding", 1100.),
    fixture!("BasicCatalogAll", "008-basic-catalog-all", 1400.),
    Story {
        component: "OpenUI",
        story: "RunSummaryStreamed",
        width: FIXTURE_WIDTH,
        height: 900.,
        build: |_, cx| {
            let surface = streamed(STREAMED, cx);
            element_fn(move |_, _| gpui::div().p(gpui::px(24.)).child(surface.clone()))
        },
    },
];
