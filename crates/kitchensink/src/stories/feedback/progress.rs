//! Web preview stories `Loader/*`, `ProgressBar/*`, `ProgressRing/*`, `ProgressSteps/*` and `Skeleton/*`.

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_feedback::prelude::*;

/// Web `grid`: `padding: 16; display: grid; grid-template-columns: repeat(4, 1fr); gap: 16`. The cells stretch to
/// the row (a Loader is a flex box centring its graphic and label), so a 16-tall loader centres in an 18-tall row.
fn loader_grid() -> Div {
    div().grid().grid_cols(4).items_center().gap(px(16.)).p(px(16.))
}

fn loader(id: &'static str, variant: LoaderVariant, tone: LoaderTone, label: &'static str) -> Loader {
    Loader::new(id).variant(variant).tone(tone).label(label)
}

pub const LOADER_VARIANTS: Story = Story {
    component: "Loader",
    story: "Variants",
    width: 494.,
    height: 50.,
    build: |_, _| {
        element_fn(|_, _| {
            loader_grid()
                .child(loader("wave", LoaderVariant::Wave, LoaderTone::Accent, "Loading files"))
                .child(loader("dots", LoaderVariant::Dots, LoaderTone::Accent, "Connecting"))
                .child(loader("orbit", LoaderVariant::Orbit, LoaderTone::Accent, "Indexing"))
                .child(loader("arc", LoaderVariant::Arc, LoaderTone::Accent, "Building"))
        })
    },
};

pub const LOADER_APOLLO_TONE: Story = Story {
    component: "Loader",
    story: "ApolloTone",
    width: 612.,
    height: 50.,
    build: |_, _| {
        element_fn(|_, _| {
            loader_grid().children(LoaderVariant::ALL.map(|variant| {
                Loader::new(gpui::SharedString::from(format!("ai-{variant:?}")))
                    .variant(variant)
                    .tone(LoaderTone::Ai)
                    .label("Apollo is thinking")
            }))
        })
    },
};

pub const LOADER_DARK_THEME: Story = Story {
    component: "Loader",
    story: "DarkTheme",
    width: 580.,
    height: 50.,
    build: |_, _| {
        element_fn(|_, cx| {
            loader_grid()
                .bg(cx.theme().color.canvas)
                .child(loader("wave", LoaderVariant::Wave, LoaderTone::Accent, "Loading files"))
                .child(loader("dots", LoaderVariant::Dots, LoaderTone::Accent, "Connecting"))
                .child(loader("orbit", LoaderVariant::Orbit, LoaderTone::Ai, "Apollo is thinking"))
                .child(loader("arc", LoaderVariant::Arc, LoaderTone::Ai, "Apollo is thinking"))
        })
    },
};

/// Web `col`: `padding: 16; display: flex; flex-direction: column; gap: 16`.
fn col() -> Div {
    div().flex().flex_col().gap(px(16.)).p(px(16.))
}

fn bar(id: &'static str, tone: ProgressTone, value: f32, label: &'static str) -> ProgressBar {
    ProgressBar::new(id).tone(tone).value(value).label(label)
}

pub const BAR_DEFAULT: Story = Story {
    component: "ProgressBar",
    story: "Default",
    width: 171.,
    height: 100.,
    build: |_, _| {
        element_fn(|_, _| {
            col()
                .child(ProgressBar::new("analyzing").value(62.).label("Analyzing…"))
                .child(ProgressBar::new("resolving").indeterminate(true).label("Resolving dependencies"))
        })
    },
};

pub const BAR_TONES: Story = Story {
    component: "ProgressBar",
    story: "Tones",
    width: 180.,
    height: 268.,
    build: |_, _| {
        element_fn(|_, _| {
            col()
                .child(bar("ink", ProgressTone::Ink, 20., "Downloading index"))
                .child(bar("accent", ProgressTone::Accent, 35., "Uploading artifacts"))
                .child(bar("success", ProgressTone::Success, 100., "Tests passed"))
                .child(bar("warning", ProgressTone::Warning, 65., "Disk usage"))
                .child(bar("danger", ProgressTone::Danger, 92., "Memory"))
                .child(bar("ai", ProgressTone::Ai, 50., "Apollo thinking"))
        })
    },
};

pub const BAR_SIZES: Story = Story {
    component: "ProgressBar",
    story: "Sizes",
    width: 134.,
    height: 142.,
    build: |_, _| {
        element_fn(|_, _| {
            col().children(
                [(ProgressSize::Xs, "Extra small"), (ProgressSize::Sm, "Small"), (ProgressSize::Md, "Medium")]
                    .map(|(size, label)| ProgressBar::new(label).size(size).value(45.).label(label)),
            )
        })
    },
};

pub const BAR_DARK_THEME: Story = Story {
    component: "ProgressBar",
    story: "DarkTheme",
    width: 179.,
    height: 184.,
    build: |_, _| {
        element_fn(|_, cx| {
            col()
                .bg(cx.theme().color.canvas)
                .child(bar("accent", ProgressTone::Accent, 35., "Uploading artifacts"))
                .child(bar("success", ProgressTone::Success, 100., "Tests passed"))
                .child(bar("ai", ProgressTone::Ai, 50., "Apollo thinking"))
                .child(ProgressBar::new("resolving").indeterminate(true).label("Resolving dependencies"))
        })
    },
};

/// Web `row`: `padding: 16; display: flex; flex-wrap: wrap; align-items: center; gap: 24`.
fn ring_row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(24.)).p(px(16.))
}

fn ring(id: &'static str, size: f32, stroke: f32, value: f32, tone: ProgressTone) -> ProgressRing {
    ProgressRing::new(id).size(size).stroke(stroke).value(value).tone(tone)
}

fn error_icon() -> Icon {
    Icon::new(IconName::Error).size(px(16.))
}

pub const RING_DEFAULT: Story = Story {
    component: "ProgressRing",
    story: "Default",
    width: 64.,
    height: 64.,
    build: |_, _| element_fn(|_, _| ring_row().child(ProgressRing::new("ring").value(72.))),
};

pub const RING_TONES: Story = Story {
    component: "ProgressRing",
    story: "Tones",
    width: 408.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, _| {
            ring_row()
                .child(ring("tests", 56., 5., 35., ProgressTone::Success))
                .child(ring("upload", 56., 5., 72., ProgressTone::Accent))
                .child(ring("disk", 56., 5., 88., ProgressTone::Warning))
                .child(ring("errors", 56., 5., 64., ProgressTone::Danger))
                .child(ring("apollo", 56., 5., 50., ProgressTone::Ai))
        })
    },
};

pub const RING_SIZES_AND_CONTENT: Story = Story {
    component: "ProgressRing",
    story: "SizesAndContent",
    width: 376.,
    height: 104.,
    build: |_, _| {
        element_fn(|_, _| {
            ring_row()
                .child(ring("r32", 32., 3., 40., ProgressTone::Ink))
                .child(ring("r48", 48., 4., 60., ProgressTone::Ink))
                .child(ring("r72", 72., 6., 88., ProgressTone::Warning))
                .child(ring("r56", 56., 5., 64., ProgressTone::Danger).child(error_icon()))
                .child(ProgressRing::new("r40").size(40.).indeterminate(true))
        })
    },
};

pub const RING_DARK_THEME: Story = Story {
    component: "ProgressRing",
    story: "DarkTheme",
    width: 424.,
    height: 104.,
    build: |_, _| {
        element_fn(|_, cx| {
            ring_row()
                .bg(cx.theme().color.canvas)
                .child(ring("tests", 56., 5., 35., ProgressTone::Success))
                .child(ring("upload", 56., 5., 72., ProgressTone::Accent))
                .child(ring("disk", 72., 6., 88., ProgressTone::Warning))
                .child(ring("apollo", 56., 5., 50., ProgressTone::Ai))
                .child(ring("errors", 56., 5., 64., ProgressTone::Danger).child(error_icon()))
        })
    },
};

/// Web ProgressSteps `DEFAULT_STEPS`.
fn default_steps() -> Vec<ProgressStep> {
    vec![
        ProgressStep::new("deps", "Resolve dependencies", StepStatus::Done),
        ProgressStep::new("compile", "Compile", StepStatus::Done),
        ProgressStep::new("test", "Run tests", StepStatus::Active),
        ProgressStep::new("package", "Package", StepStatus::Pending),
    ]
}

/// Web story `BUILD`.
fn build_steps() -> Vec<ProgressStep> {
    vec![
        ProgressStep::new("a", "Resolve dependencies", StepStatus::Done).description("42 packages"),
        ProgressStep::new("b", "Compile", StepStatus::Error).description("1 error"),
        ProgressStep::new("c", "Run tests", StepStatus::Active),
        ProgressStep::new("d", "Package", StepStatus::Pending),
    ]
}

pub const STEPS_HORIZONTAL: Story = Story {
    component: "ProgressSteps",
    story: "Horizontal",
    width: 342.,
    height: 96.,
    build: |_, _| element_fn(|_, _| div().p(px(16.)).child(ProgressSteps::new("steps", default_steps()))),
};

pub const STEPS_VERTICAL: Story = Story {
    component: "ProgressSteps",
    story: "Vertical",
    width: 197.,
    height: 200.,
    build: |_, _| {
        element_fn(|_, _| {
            div()
                .flex()
                .items_start()
                .p(px(16.))
                .child(ProgressSteps::new("build", build_steps()).orientation(StepsOrientation::Vertical))
        })
    },
};

pub const STEPS_DARK_THEME: Story = Story {
    component: "ProgressSteps",
    story: "DarkTheme",
    width: 342.,
    height: 288.,
    build: |_, _| {
        element_fn(|_, cx| {
            div()
                .flex()
                .flex_col()
                .gap(px(24.))
                .p(px(16.))
                .bg(cx.theme().color.canvas)
                .child(ProgressSteps::new("steps", default_steps()))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .child(ProgressSteps::new("build", build_steps()).orientation(StepsOrientation::Vertical)),
                )
        })
    },
};

/// Web `row`: `display: flex; align-items: center; gap: 12`.
fn skeleton_row() -> Div {
    div().flex().items_center().gap(px(12.))
}

fn shapes(with_chip: bool) -> Div {
    skeleton_row()
        .child(Skeleton::new("avatar").width(px(40.)).height(40.).radius(SkeletonRadius::Full))
        .child(Skeleton::new("line").width(px(160.)).height(14.).radius(SkeletonRadius::Control))
        .child(Skeleton::new("card").width(px(120.)).height(40.).radius(SkeletonRadius::Card))
        .children(with_chip.then(|| Skeleton::new("chip").width(px(56.)).height(20.).radius(SkeletonRadius::Chip)))
}

pub const SKELETON_LINES: Story = Story {
    component: "Skeleton",
    story: "Lines",
    width: 32.,
    height: 78.,
    build: |_, _| element_fn(|_, _| col().child(Skeleton::new("lines"))),
};

pub const SKELETON_SHAPES: Story = Story {
    component: "Skeleton",
    story: "Shapes",
    width: 444.,
    height: 72.,
    build: |_, _| element_fn(|_, _| col().child(shapes(true))),
};

pub const SKELETON_LIST_ITEM: Story = Story {
    component: "Skeleton",
    story: "ListItem",
    width: 76.,
    height: 160.,
    build: |_, _| {
        element_fn(|_, _| {
            col().children(["a", "b", "c"].map(|key| {
                skeleton_row()
                    .child(
                        Skeleton::new(gpui::SharedString::from(format!("avatar-{key}")))
                            .width(px(32.))
                            .height(32.)
                            .radius(SkeletonRadius::Full),
                    )
                    .child(
                        div().flex_1().child(Skeleton::new(gpui::SharedString::from(format!("lines-{key}"))).lines(2)),
                    )
            }))
        })
    },
};

pub const SKELETON_DARK_THEME: Story = Story {
    component: "Skeleton",
    story: "DarkTheme",
    width: 376.,
    height: 134.,
    build: |_, _| {
        element_fn(|_, cx| col().bg(cx.theme().color.canvas).child(Skeleton::new("lines")).child(shapes(false)))
    },
};
