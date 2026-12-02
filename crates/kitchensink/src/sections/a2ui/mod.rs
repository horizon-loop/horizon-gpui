//! Gallery sections for `horizon-a2ui` (cargo feature `a2ui`): A2UI 1.0 surfaces an agent would send, drawn with
//! HorizonUI. `a2ui-basic` replays the A2UI Basic Catalog's own examples; `a2ui-horizon` the HorizonUI catalog's
//! shared fixtures (`horizon-ui/a2ui/fixtures`). Actions and agent function calls are printed to stderr.

#[path = "../../stories/a2ui/streams.rs"]
pub mod streams;

use crate::registry::{Page, Section};
use gpui::{App, Window};

pub const SECTIONS: &[Section] = &[
    Section { id: "a2ui-basic", title: "Basic Catalog", build: basic },
    Section { id: "a2ui-horizon", title: "HorizonUI catalog", build: horizon },
];

fn basic(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.note(
        "A2UI Basic Catalog example streams (a2ui-project/a2ui, Apache-2.0) replayed through the Rust renderer. Inputs \
         write to the surface's data model; buttons send actions (printed to stderr).",
    );
    for stream in streams::BASIC {
        let surface = streams::surface(stream, window, cx);
        page.demo(stream.title, move |_, _| surface.clone());
    }
}

fn horizon(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.note("The HorizonUI catalog's shared fixtures, the same streams every HorizonUI renderer draws.");
    for stream in streams::HORIZON {
        let surface = streams::surface(stream, window, cx);
        page.demo(stream.title, move |_, _| surface.clone());
    }
}
