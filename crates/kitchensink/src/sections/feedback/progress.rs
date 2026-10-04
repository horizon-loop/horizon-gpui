//! `progress` page: Loader, ProgressBar, ProgressRing, ProgressSteps, Skeleton. Animated looks hold their resting
//! frame (`.animated(false)`: no frames) until "Play animations" is on; then each animates in its own isolated cached
//! view.

use crate::registry::Page;
use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};
use horizon_core::Size;
use horizon_core::prelude::*;
use horizon_feedback::prelude::*;

fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(24.))
}

/// The page's play switch. Rows read `playing`; toggling notifies this view, which re-renders the page rows.
struct Motion {
    playing: bool,
}

impl Render for Motion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        Button::new("progress-motion-toggle", if playing { "Pause" } else { "Play animations" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.playing = !this.playing;
                cx.notify();
            }))
    }
}

/// Play toggle first: `measure progress --click 340,140` presses it (the first demo row).
pub fn build(page: &mut Page, _window: &mut Window, cx: &mut App) {
    let motion = cx.new(|_| Motion { playing: false });
    page.note("Loaders, indeterminate bars and rings, the AI shimmer, the active step's spinner and skeletons rest until played.");
    let toggle = motion.clone();
    page.demo("Motion", move |_, _| div().flex().child(toggle.clone()));
    loaders(page, &motion);
    bars(page, &motion, cx);
    rings(page, &motion);
    steps(page, &motion, cx);
    skeletons(page, &motion);
}

fn playing(motion: &Entity<Motion>, cx: &App) -> bool {
    motion.read(cx).playing
}

fn loaders(page: &mut Page, motion: &Entity<Motion>) {
    page.heading("Loader", Some("Wave, dots, orbit and arc with a shimmering label; accent and AI tones."));
    for tone in [LoaderTone::Accent, LoaderTone::Ai] {
        let motion = motion.clone();
        page.row(move |_, cx| {
            let play = playing(&motion, cx);
            row().gap(px(32.)).children(LoaderVariant::ALL.map(|variant| {
                let label = match (tone, variant) {
                    (LoaderTone::Ai, _) => "Apollo is thinking",
                    (_, LoaderVariant::Wave) => "Loading files",
                    (_, LoaderVariant::Dots) => "Connecting",
                    (_, LoaderVariant::Orbit) => "Indexing",
                    (_, LoaderVariant::Arc) => "Building",
                };
                Loader::new(SharedString::from(format!("loader-{tone:?}-{variant:?}")))
                    .variant(variant)
                    .tone(tone)
                    .label(label)
                    .animated(play)
            }))
        });
    }
}

/// A determinate bar the demo drives, to show the 260 ms value transition.
struct LiveBar {
    value: f32,
}

impl Render for LiveBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let step = |delta: f32| {
            cx.listener(move |this: &mut LiveBar, _, _, cx| {
                this.value = (this.value + delta).clamp(0., 100.);
                cx.notify();
            })
        };
        row()
            .child(div().w(px(320.)).child(
                ProgressBar::new("live-bar").tone(ProgressTone::Accent).value(self.value).label("Uploading artifacts"),
            ))
            .child(ProgressRing::new("live-ring").size(40.).stroke(4.).tone(ProgressTone::Accent).value(self.value))
            .child(Button::new("live-minus", "−10").size(Size::Sm).on_click(step(-10.)))
            .child(Button::new("live-plus", "+10").size(Size::Sm).on_click(step(10.)))
    }
}

fn bars(page: &mut Page, motion: &Entity<Motion>, cx: &mut App) {
    page.heading("ProgressBar", Some("Ink by default, five tones, three sizes; indeterminate sweeps in accent."));
    let tones = [
        (ProgressTone::Ink, 20., "Downloading index"),
        (ProgressTone::Accent, 35., "Uploading artifacts"),
        (ProgressTone::Success, 100., "Tests passed"),
        (ProgressTone::Warning, 65., "Disk usage"),
        (ProgressTone::Danger, 92., "Memory"),
        (ProgressTone::Ai, 50., "Apollo thinking"),
    ];
    for chunk in tones.chunks(3) {
        let chunk = chunk.to_vec();
        let motion = motion.clone();
        page.row(move |_, cx| {
            let play = playing(&motion, cx);
            row().children(chunk.iter().map(|&(tone, value, label)| {
                div().w(px(240.)).child(
                    ProgressBar::new(SharedString::from(format!("bar-{tone:?}")))
                        .tone(tone)
                        .value(value)
                        .label(label)
                        .animated(play),
                )
            }))
        });
    }
    page.demo("Sizes", |_, _| {
        row().children(
            [(ProgressSize::Xs, "Extra small"), (ProgressSize::Sm, "Small"), (ProgressSize::Md, "Medium")].map(
                |(size, label)| div().w(px(240.)).child(ProgressBar::new(label).size(size).value(45.).label(label)),
            ),
        )
    });
    let indeterminate = motion.clone();
    page.demo("Indeterminate", move |_, cx| {
        let play = playing(&indeterminate, cx);
        row()
            .child(div().w(px(240.)).child(
                ProgressBar::new("bar-indet").indeterminate(true).label("Resolving dependencies").animated(play),
            ))
            .child(
                div().w(px(240.)).child(
                    ProgressBar::new("bar-indet-ai")
                        .indeterminate(true)
                        .tone(ProgressTone::Ai)
                        .label("Apollo is planning")
                        .animated(play),
                ),
            )
    });
    let live = cx.new(|_| LiveBar { value: 40. });
    page.demo("Value transition", move |_, _| live.clone());
}

fn rings(page: &mut Page, motion: &Entity<Motion>) {
    page.heading("ProgressRing", Some("Value arc from 12 o'clock; the AI tone strokes the gradient."));
    page.demo("Tones", |_, _| {
        row().child(ProgressRing::new("ring-ink").size(56.).stroke(5.).value(72.)).children(
            [
                (ProgressTone::Success, 35.),
                (ProgressTone::Accent, 72.),
                (ProgressTone::Warning, 88.),
                (ProgressTone::Danger, 64.),
                (ProgressTone::Ai, 50.),
            ]
            .map(|(tone, value)| {
                ProgressRing::new(SharedString::from(format!("ring-{tone:?}")))
                    .size(56.)
                    .stroke(5.)
                    .value(value)
                    .tone(tone)
            }),
        )
    });
    let motion = motion.clone();
    page.demo("Sizes, content and indeterminate", move |_, cx| {
        let play = playing(&motion, cx);
        row()
            .child(ProgressRing::new("ring-32").value(40.))
            .child(ProgressRing::new("ring-48").size(48.).stroke(4.).value(60.))
            .child(ProgressRing::new("ring-72").size(72.).stroke(6.).value(88.).tone(ProgressTone::Warning))
            .child(
                ProgressRing::new("ring-icon")
                    .size(56.)
                    .stroke(5.)
                    .value(64.)
                    .tone(ProgressTone::Danger)
                    .child(Icon::new(IconName::Error).size(px(16.))),
            )
            .child(ProgressRing::new("ring-indet").size(40.).indeterminate(true).animated(play))
            .child(
                ProgressRing::new("ring-indet-ai").size(40.).indeterminate(true).tone(ProgressTone::Ai).animated(play),
            )
    });
}

/// Steps the demo advances, to show the connector fill transition.
struct LiveSteps {
    done: usize,
    motion: Entity<Motion>,
}

const STEP_LABELS: [(&str, &str); 4] =
    [("deps", "Resolve dependencies"), ("compile", "Compile"), ("test", "Run tests"), ("package", "Package")];

impl Render for LiveSteps {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let done = self.done;
        let play = self.motion.read(cx).playing;
        let steps = STEP_LABELS.iter().enumerate().map(|(i, &(id, label))| {
            let status = if i < done {
                StepStatus::Done
            } else if i == done {
                StepStatus::Active
            } else {
                StepStatus::Pending
            };
            ProgressStep::new(id, label, status)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(px(420.))
            .child(ProgressSteps::new("live-steps", steps).animated(play))
            .child(
                div().flex().gap(px(8.)).child(
                    Button::new("live-steps-advance", if done >= STEP_LABELS.len() { "Restart" } else { "Advance" })
                        .size(Size::Sm)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.done = (this.done + 1) % (STEP_LABELS.len() + 1);
                            cx.notify();
                        })),
                ),
            )
    }
}

fn steps(page: &mut Page, motion: &Entity<Motion>, cx: &mut App) {
    page.heading("ProgressSteps", Some("Done, error, active (spinner) and pending nodes; connectors fill once done."));
    let live = cx.new(|_| LiveSteps { done: 2, motion: motion.clone() });
    // The live steps re-render when the motion switch flips: they read it in their own render.
    cx.observe(motion, {
        let live = live.downgrade();
        move |_, cx| {
            let _ = live.update(cx, |_, cx| cx.notify());
        }
    })
    .detach();
    page.demo("Horizontal (advance to see the connector fill)", move |_, _| live.clone());
    let motion = motion.clone();
    page.demo("Vertical with descriptions", move |_, cx| {
        let play = playing(&motion, cx);
        div().w(px(320.)).child(
            ProgressSteps::new(
                "build-steps",
                [
                    ProgressStep::new("a", "Resolve dependencies", StepStatus::Done).description("42 packages"),
                    ProgressStep::new("b", "Compile", StepStatus::Error).description("1 error"),
                    ProgressStep::new("c", "Run tests", StepStatus::Active),
                    ProgressStep::new("d", "Package", StepStatus::Pending),
                ],
            )
            .orientation(StepsOrientation::Vertical)
            .animated(play),
        )
    });
}

fn skeletons(page: &mut Page, motion: &Entity<Motion>) {
    page.heading("Skeleton", Some("Loading placeholders: text lines, shapes, a list item."));
    let lines = motion.clone();
    page.demo("Lines", move |_, cx| div().w(px(360.)).child(Skeleton::new("sk-lines").animated(playing(&lines, cx))));
    let shapes = motion.clone();
    page.demo("Shapes", move |_, cx| {
        let play = playing(&shapes, cx);
        row()
            .gap(px(12.))
            .child(Skeleton::new("sk-avatar").width(px(40.)).height(40.).radius(SkeletonRadius::Full).animated(play))
            .child(Skeleton::new("sk-line").width(px(160.)).height(14.).radius(SkeletonRadius::Control).animated(play))
            .child(Skeleton::new("sk-card").width(px(120.)).height(40.).radius(SkeletonRadius::Card).animated(play))
            .child(Skeleton::new("sk-chip").width(px(56.)).height(20.).radius(SkeletonRadius::Chip).animated(play))
    });
    let item = motion.clone();
    page.demo("List item", move |_, cx| {
        let play = playing(&item, cx);
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .w(px(360.))
            .child(
                Skeleton::new("sk-item-avatar").width(px(32.)).height(32.).radius(SkeletonRadius::Full).animated(play),
            )
            .child(div().flex_1().child(Skeleton::new("sk-item-lines").lines(2).animated(play)))
    });
}
