//! A2UI surfaces as fixed-size stories, for headless shots (`kitchensink shot A2UI/<Story> out.png`). These are not
//! web fidelity stories: the web draws the same streams with `@horizonloop/a2ui`. The fixture stories (all but
//! ContactForm) use the web fixture page's frame, a 760px column with 24px padding on the canvas, so horizon-ui's
//! `npm run a2ui:parity` can score them against the web shots at the same width.

pub mod streams;

use crate::registry::{Story, element_fn};
use gpui::{ParentElement, Styled};

/// The web fixture page's column width (`packages/a2ui/preview/main.tsx`, `maxWidth: 760, padding: 24`).
const FIXTURE_WIDTH: f32 = 760.;

fn story(index: usize, basic: bool) -> &'static streams::Stream {
    if basic { &streams::BASIC[index] } else { &streams::HORIZON[index] }
}

/// A fixture story: the stream's surface in the web fixture page's 24px padding.
macro_rules! fixture {
    ($story:literal, $index:literal, $basic:literal, $height:literal) => {
        Story {
            component: "A2UI",
            story: $story,
            width: FIXTURE_WIDTH,
            height: $height,
            build: |window, cx| {
                let surface = streams::surface(story($index, $basic), window, cx);
                element_fn(move |_, _| gpui::div().p(gpui::px(24.)).child(surface.clone()))
            },
        }
    };
}

pub const STORIES: &[Story] = &[
    Story {
        component: "A2UI",
        story: "ContactForm",
        width: 560.,
        height: 720.,
        build: |window, cx| {
            let surface = streams::surface(story(0, true), window, cx);
            element_fn(move |_, _| gpui::div().p(gpui::px(16.)).child(surface.clone()))
        },
    },
    fixture!("ApprovalCard", 0, false, 720.),
    fixture!("RunSummary", 1, false, 900.),
    fixture!("SettingsForm", 2, false, 900.),
    fixture!("DiffReview", 3, false, 1000.),
    fixture!("Blueprint", 4, false, 640.),
    fixture!("Question", 5, false, 760.),
    fixture!("ReviewFinding", 6, false, 1100.),
    fixture!("BasicCatalogAll", 4, true, 1400.),
];
