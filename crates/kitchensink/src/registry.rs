//! The gallery registries every category fills: [`Section`]s (gallery pages) and [`Story`]s (web preview stories
//! for fidelity). Each category registers from `src/sections/<cat>/mod.rs` and `src/stories/<cat>/mod.rs`:
//!
//! ```ignore
//! // src/sections/<cat>/mod.rs
//! use crate::registry::{Page, Section};
//! pub const SECTIONS: &[Section] = &[Section { id: "buttons", title: "Buttons", build: buttons }];
//! fn buttons(page: &mut Page, _window: &mut Window, cx: &mut App) {
//!     page.heading("Variants", Some("Every variant at the default size."));
//!     page.demo("Primary", |_, _| Button::new("primary", "Save").variant(ButtonVariant::Primary));
//!     let field = cx.new(|cx| TextField::new(cx)); // stateful demo: create once, here
//!     page.demo("Text field", move |_, _| field.clone());
//! }
//!
//! // src/stories/<cat>/mod.rs
//! use crate::registry::{Story, element_fn};
//! pub const STORIES: &[Story] = &[Story {
//!     component: "Tag", story: "Plain", width: 322., height: 54.,
//!     build: |_, _| element_fn(|_, _| div().flex().gap(px(8.)).p(px(16.)).child(Tag::new("infra"))),
//! }];
//! ```
//!
//! Performance is the default: a section page is one virtualized `list()` of the rows a builder adds; only rows
//! near the viewport are built, each frame they are visible. Hover/press styles notify the page view, which
//! re-renders only its visible rows (the sidebar and title bar are separate cached views). So: keep rows short
//! (no taller than about one card; split a tall demo into several rows), and create stateful entities once in the
//! builder, never inside a row closure.

use gpui::{AnyElement, App, IntoElement, SharedString, Window};

/// Renders an element; called every frame the element is visible. Stateless closures rebuild components from the
/// theme each call (so theme switches just work); stateful demos capture `Entity` handles created once by the
/// builder.
pub type ElementFn = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Boxes a render closure into an [`ElementFn`].
pub fn element_fn<E: IntoElement>(render: impl Fn(&mut Window, &mut App) -> E + 'static) -> ElementFn {
    Box::new(move |window, cx| render(window, cx).into_any_element())
}

/// One gallery page, listed in the sidebar under its category.
pub struct Section {
    /// Unique across the gallery, kebab-case: the CLI name (`kitchensink run buttons`) and the sidebar key.
    pub id: &'static str,
    /// Sidebar label and page title.
    pub title: &'static str,
    /// Adds the page's rows. Runs once, the first time the page is opened in a window; the rows' render closures
    /// then run for each frame the row is visible.
    pub build: fn(&mut Page, &mut Window, &mut App),
}

/// A category's sidebar group: its title and its sections, in sidebar order.
pub struct Category {
    pub title: &'static str,
    pub sections: &'static [Section],
}

/// One web preview story (`horizon-ui/.design-sync/previews/<component>.tsx`, export `<story>`),
/// ported for pixel comparison. CLI name `<component>/<story>`; fidelity file `<component>--<story>--<theme>.png`.
pub struct Story {
    /// Web component file name, e.g. `"Card"`.
    pub component: &'static str,
    /// Web export name, e.g. `"Elevations"`.
    pub story: &'static str,
    /// The web story box in CSS px (the web PNG is 2x this): the default shot size. `fidelity/run.sh` passes the
    /// web PNG's size instead, so a mismatch here only affects standalone shots.
    pub width: f32,
    pub height: f32,
    /// Runs once per window and returns the story's render closure. The story fills the `width` x `height` box,
    /// on the theme canvas, with the base text style.
    pub build: fn(&mut Window, &mut App) -> ElementFn,
}

impl Story {
    pub fn matches(&self, name: &str) -> bool {
        name.split_once('/').is_some_and(|(component, story)| component == self.component && story == self.story)
    }
}

/// The rows of one section page, in order. Each row is its own list item: built only near the viewport.
#[derive(Default)]
pub struct Page {
    pub(crate) rows: Vec<Row>,
}

pub(crate) enum Row {
    Heading { title: SharedString, description: Option<SharedString> },
    Note(SharedString),
    Demo { label: SharedString, render: ElementFn },
    Plain(ElementFn),
}

impl Page {
    /// A sub-heading inside the page (the page title itself is added by the app).
    pub fn heading(&mut self, title: impl Into<SharedString>, description: Option<&'static str>) -> &mut Self {
        self.rows.push(Row::Heading { title: title.into(), description: description.map(SharedString::from) });
        self
    }

    /// A paragraph of muted explanatory text.
    pub fn note(&mut self, text: impl Into<SharedString>) -> &mut Self {
        self.rows.push(Row::Note(text.into()));
        self
    }

    /// A labelled demo: a small muted label above the content. The usual row.
    pub fn demo<E: IntoElement>(
        &mut self,
        label: impl Into<SharedString>,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> &mut Self {
        self.rows.push(Row::Demo { label: label.into(), render: element_fn(render) });
        self
    }

    /// A bare row with the page's horizontal padding and nothing else.
    pub fn row<E: IntoElement>(&mut self, render: impl Fn(&mut Window, &mut App) -> E + 'static) -> &mut Self {
        self.rows.push(Row::Plain(element_fn(render)));
        self
    }
}
