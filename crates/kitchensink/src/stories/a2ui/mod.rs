//! A2UI surfaces as fixed-size stories, for headless shots (`kitchensink shot A2UI/<Story> out.png`). These are not
//! web fidelity stories: the web draws the same streams with `@horizonloop/a2ui`.

pub mod streams;

use crate::registry::{Story, element_fn};
use gpui::{ParentElement, Styled};

fn story(index: usize, basic: bool) -> &'static streams::Stream {
    if basic { &streams::BASIC[index] } else { &streams::HORIZON[index] }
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
    Story {
        component: "A2UI",
        story: "ApprovalCard",
        width: 640.,
        height: 720.,
        build: |window, cx| {
            let surface = streams::surface(story(0, false), window, cx);
            element_fn(move |_, _| gpui::div().p(gpui::px(16.)).child(surface.clone()))
        },
    },
    Story {
        component: "A2UI",
        story: "RunSummary",
        width: 720.,
        height: 720.,
        build: |window, cx| {
            let surface = streams::surface(story(1, false), window, cx);
            element_fn(move |_, _| gpui::div().p(gpui::px(16.)).child(surface.clone()))
        },
    },
];
