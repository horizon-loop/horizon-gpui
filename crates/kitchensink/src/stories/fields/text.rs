//! Web preview stories `TextArea/*`, `SearchField/*`, `NumberField/*`, and `TextField/InFormField`,
//! `TextField/DarkTheme` (they need `FormField`, so they live with this slice).

use super::{col, dark_col};
use crate::registry::{Story, element_fn};
use gpui::{AppContext, Entity, ParentElement, Window};
use horizon_core::prelude::*;
use horizon_fields::prelude::*;

// TextArea ------------------------------------------------------------------------------------------------------

pub const TEXT_AREA_DEFAULT: Story = Story {
    component: "TextArea",
    story: "Default",
    width: 380.,
    height: 196.,
    build: |window, cx| {
        let areas = [
            cx.new(|cx| TextArea::new("description", window, cx).placeholder("Describe the change…")),
            cx.new(|cx| {
                TextArea::new("commit", window, cx)
                    .default_value("Refactor InvoiceService to use RateTable.\nRate lookup moves out of the service layer.")
            }),
        ];
        element_fn(move |_, _| col(12., 380.).children(areas.iter().cloned()))
    },
};

pub const TEXT_AREA_STATES: Story = Story {
    component: "TextArea",
    story: "States",
    width: 380.,
    height: 196.,
    build: |window, cx| {
        let areas = [
            cx.new(|cx| {
                TextArea::new("snippet", window, cx)
                    .state(ControlState::Focused)
                    .mono(true)
                    .default_value("val rate = table.lookup(plan)\nval total = rate * units")
            }),
            cx.new(|cx| TextArea::new("disabled", window, cx).disabled(true).default_value("Locked while the review is open")),
        ];
        element_fn(move |_, _| col(12., 380.).children(areas.iter().cloned()))
    },
};

pub const TEXT_AREA_IN_FORM_FIELD: Story = Story {
    component: "TextArea",
    story: "InFormField",
    width: 380.,
    height: 170.,
    build: |window, cx| {
        let area = cx.new(|cx| {
            TextArea::new("commit", window, cx).validation(Validation::Error).default_value(
                "Refactor InvoiceService so that every rate lookup goes through the new RateTable\n\nKeeps old behaviour.",
            )
        });
        element_fn(move |_, _| {
            col(12., 380.).child(
                FormField::new()
                    .label("Commit message")
                    .message("Summary line is over 72 characters")
                    .validation(Validation::Error)
                    .required(true)
                    .child(area.clone()),
            )
        })
    },
};

pub const TEXT_AREA_DARK: Story = Story {
    component: "TextArea",
    story: "DarkTheme",
    width: 380.,
    height: 196.,
    build: |window, cx| {
        let areas = [
            cx.new(|cx| TextArea::new("description", window, cx).placeholder("Describe the change…")),
            cx.new(|cx| {
                TextArea::new("snippet", window, cx)
                    .state(ControlState::Focused)
                    .mono(true)
                    .default_value("val rate = table.lookup(plan)\nval total = rate * units")
            }),
        ];
        element_fn(move |_, cx| dark_col(12., 380., cx).children(areas.iter().cloned()))
    },
};

// SearchField ---------------------------------------------------------------------------------------------------

fn search(id: &'static str, cx: &mut gpui::App, build: impl FnOnce(SearchField) -> SearchField) -> Entity<SearchField> {
    cx.new(|cx| build(SearchField::new(id, cx)))
}

fn search_defaults(cx: &mut gpui::App) -> [Entity<SearchField>; 3] {
    [
        search("everywhere", cx, |s| s.shortcut(["⌘", "K"]).placeholder("Search everywhere")),
        search("search", cx, |s| s.default_value("rate table")),
        search("searching", cx, |s| s.loading(true).default_value("RateTable")),
    ]
}

pub const SEARCH_DEFAULT: Story = Story {
    component: "SearchField",
    story: "Default",
    width: 340.,
    height: 158.,
    build: |_, cx| {
        let fields = search_defaults(cx);
        element_fn(move |_, _| col(12., 340.).children(fields.iter().cloned()))
    },
};

pub const SEARCH_SIZES: Story = Story {
    component: "SearchField",
    story: "Sizes",
    width: 340.,
    height: 156.,
    build: |_, cx| {
        let fields = [
            search("small", cx, |s| s.size(FieldSize::Sm).placeholder("Filter files")),
            search("medium", cx, |s| s.size(FieldSize::Md).placeholder("Filter files")),
            search("large", cx, |s| s.size(FieldSize::Lg).placeholder("Filter files")),
        ];
        element_fn(move |_, _| col(12., 340.).children(fields.iter().cloned()))
    },
};

pub const SEARCH_STATES: Story = Story {
    component: "SearchField",
    story: "States",
    width: 340.,
    height: 112.,
    build: |_, cx| {
        let fields = [
            search("focused", cx, |s| s.state(ControlState::Focused).default_value("InvoiceService")),
            search("disabled", cx, |s| s.disabled(true).placeholder("Indexing…")),
        ];
        element_fn(move |_, _| col(12., 340.).children(fields.iter().cloned()))
    },
};

pub const SEARCH_DARK: Story = Story {
    component: "SearchField",
    story: "DarkTheme",
    width: 340.,
    height: 158.,
    build: |_, cx| {
        let fields = search_defaults(cx);
        element_fn(move |_, cx| dark_col(12., 340., cx).children(fields.iter().cloned()))
    },
};

// NumberField ---------------------------------------------------------------------------------------------------

fn number(id: &'static str, window: &mut Window, cx: &mut gpui::App, build: impl FnOnce(NumberField) -> NumberField) -> Entity<NumberField> {
    cx.new(|cx| build(NumberField::new(id, window, cx)))
}

pub const NUMBER_DEFAULT: Story = Story {
    component: "NumberField",
    story: "Default",
    width: 280.,
    height: 158.,
    build: |window, cx| {
        let fields = [
            number("font-size", window, cx, |n| n.default_value(12.).unit("px")),
            number("indent", window, cx, |n| n.default_value(4.)),
            // Above the default max (100): shown as given, the up stepper faded, like the web.
            number("debounce", window, cx, |n| n.default_value(120.).unit("ms")),
        ];
        element_fn(move |_, _| col(12., 280.).children(fields.iter().cloned()))
    },
};

pub const NUMBER_SIZES: Story = Story {
    component: "NumberField",
    story: "Sizes",
    width: 280.,
    height: 156.,
    build: |window, cx| {
        let fields = [
            number("small", window, cx, |n| n.size(FieldSize::Sm).default_value(4.)),
            number("medium", window, cx, |n| n.size(FieldSize::Md).default_value(8.)),
            number("large", window, cx, |n| n.size(FieldSize::Lg).default_value(16.)),
        ];
        element_fn(move |_, _| col(12., 280.).children(fields.iter().cloned()))
    },
};

pub const NUMBER_STATES: Story = Story {
    component: "NumberField",
    story: "States",
    width: 280.,
    height: 154.,
    build: |window, cx| {
        let parallel = number("parallel", window, cx, |n| n.default_value(48.).validation(Validation::Error));
        let disabled = number("disabled", window, cx, |n| n.disabled(true).default_value(8.));
        element_fn(move |_, _| {
            col(12., 280.)
                .child(
                    FormField::new()
                        .label("Max parallel tests")
                        .message("Must be 32 or lower")
                        .validation(Validation::Error)
                        .child(parallel.clone()),
                )
                .child(disabled.clone())
        })
    },
};

pub const NUMBER_DARK: Story = Story {
    component: "NumberField",
    story: "DarkTheme",
    width: 280.,
    height: 150.,
    build: |window, cx| {
        let fields = [
            number("font-size", window, cx, |n| n.default_value(12.).unit("px")),
            number("indent", window, cx, |n| n.size(FieldSize::Sm).default_value(4.)),
            number("disabled", window, cx, |n| n.disabled(true).default_value(8.)),
        ];
        element_fn(move |_, cx| dark_col(12., 280., cx).children(fields.iter().cloned()))
    },
};

// TextField (the two stories that need FormField) ---------------------------------------------------------------

pub const TEXT_FIELD_IN_FORM_FIELD: Story = Story {
    component: "TextField",
    story: "InFormField",
    width: 360.,
    height: 192.,
    build: |window, cx| {
        let branch = cx.new(|cx| TextField::new("branch", window, cx).default_value("feature/rate-table").validation(Validation::Error));
        let name = cx.new(|cx| TextField::new("display-name", window, cx).default_value("Billing service"));
        element_fn(move |_, _| {
            col(12., 360.)
                .child(
                    FormField::new()
                        .label("Branch name")
                        .message("A branch with this name already exists")
                        .validation(Validation::Error)
                        .required(true)
                        .child(branch.clone()),
                )
                .child(FormField::new().label("Display name").hint("Shown in the sidebar").child(name.clone()))
        })
    },
};

pub const TEXT_FIELD_DARK: Story = Story {
    component: "TextField",
    story: "DarkTheme",
    width: 360.,
    height: 200.,
    build: |window, cx| {
        let branch = cx.new(|cx| TextField::new("branch", window, cx).default_value("feature/rate-table"));
        let focused = cx.new(|cx| TextField::new("focused", window, cx).state(ControlState::Focused).default_value("Focused"));
        let rates = cx.new(|cx| TextField::new("rates", window, cx).default_value("feature/rates").validation(Validation::Success));
        element_fn(move |_, cx| {
            dark_col(12., 360., cx).child(branch.clone()).child(focused.clone()).child(
                FormField::new().label("Branch name").message("Name is available").validation(Validation::Success).child(rates.clone()),
            )
        })
    },
};
