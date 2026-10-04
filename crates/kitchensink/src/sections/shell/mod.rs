//! Gallery sections for `horizon-shell` (cargo feature `shell`). Owned by the shell slice; see `crate::registry`.
//!
//! - `shell`: every shell component, one short row per demo. Live animations (the run status pulse, the building bar,
//!   the Apollo key's pulse and live dot) sit behind a Play toggle in one small cached view, so the page idles at 0.
//! - `shell-frame`: the full IDE frame (the AppFrame `ApolloSession` story) in one row; its slots are cached views,
//!   so idle is 0 and a split drag step re-renders only the frame and the slots whose size changed.
//! - `shell-problems`: a ProblemsList of 1,000 problems (a virtualized `list()`).
//! - `shell-tabs`: ten EditorTabs strips of 40 tabs, each its own cached entity (a hover repaints one strip).
//!
//! The stories' fixtures and builders are shared through `#[path]` (the stories module is private).

use crate::registry::{Page, Section};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString, StyleRefinement, Styled,
    Window, div, px,
};
use horizon_core::prelude::*;
use horizon_shell::prelude::*;

#[allow(dead_code)]
#[path = "../../stories/shell/fixtures.rs"]
mod fixtures;
#[allow(dead_code)]
#[path = "../../stories/shell/dock.rs"]
mod dock;
#[allow(dead_code)]
#[path = "../../stories/shell/frame.rs"]
mod frame;
#[allow(dead_code)]
#[path = "../../stories/shell/lists.rs"]
mod lists;

pub const SECTIONS: &[Section] = &[
    Section { id: "shell", title: "Shell", build: shell },
    Section { id: "shell-frame", title: "IDE frame", build: shell_frame },
    Section { id: "shell-problems", title: "Problems (1,000)", build: shell_problems },
    Section { id: "shell-tabs", title: "Editor tabs (40)", build: shell_tabs },
];

/// The live-status demo: everything that animates, behind Play.
struct LiveDemo {
    playing: bool,
}

impl Render for LiveDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div().flex().child(
                    Button::new("play", if playing { "Pause" } else { "Play" })
                        .variant(ButtonVariant::Secondary)
                        .size(Size::Sm)
                        .leading(if playing { IconName::Pause } else { IconName::Play })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.playing = !this.playing;
                            cx.notify();
                        })),
                ),
            )
            .child(
                TitleBar::new("live-title")
                    .project("billing")
                    .branch("rate-table")
                    .ai_active(playing)
                    .animated(playing)
                    .on_stop(|_, _, _| {})
                    .run_widget(fixtures::demo_run_control("live-run").status(RunStatus::Running).animated(playing)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(fixtures::demo_run_control("live-build").status(RunStatus::Building).animated(playing))
                    .child(
                        StatusBar::new("live-status")
                            .flex_1()
                            .animated(playing)
                            .progress(StatusProgress::indeterminate("Running tests")),
                    ),
            )
    }
}

fn shell(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.note(
        "The IDE shell: title bar, run control, dock bars and panels, editor tabs, path bar, problems, status bar and \
         the settings layout. The full frame, the 1,000-problem list and the 40-tab strips have their own pages.",
    );

    page.heading("Title bar", Some("Platform chrome, project and branch chips, the run widget and the key tray."));
    page.demo("Mac, idle", |_, _| fixtures::demo_title_bar("mac"));
    page.demo("Windows, building", |_, _| {
        TitleBar::new("win")
            .project("kotlin-service")
            .branch("feature/rate-table")
            .platform(Platform::Windows)
            .run_widget(fixtures::demo_run_control("win-run").status(RunStatus::Building).animated(false))
    });
    page.demo("Linux, debugging", |_, _| {
        TitleBar::new("linux")
            .project("billing-api")
            .branch("main")
            .platform(Platform::Linux)
            .run_widget(fixtures::demo_run_control("linux-run").status(RunStatus::Debugging).animated(false).configuration("billing-service"))
    });
    let live = cx.new(|_| LiveDemo { playing: false });
    page.demo("Live statuses (Play animates the pulses and bars)", move |_, _| live.clone());

    page.heading("Run control", Some("Idle, running, debugging and building; the chip opens the configuration menu."));
    page.row(|_, _| {
        div().flex().flex_wrap().gap(px(24.)).children(
            [RunStatus::Idle, RunStatus::Running, RunStatus::Debugging, RunStatus::Building]
                .map(|s| fixtures::demo_run_control(s.name()).status(s).animated(false)),
        )
    });

    page.heading("Status bar", Some("Flat on the canvas: the path, a running task, items (buttons with tooltips)."));
    page.demo("Default", |_, _| fixtures::demo_status_bar("status"));
    page.demo("Determinate task", |_, _| {
        StatusBar::new("progress")
            .left(fixtures::status_path("path", &["billing", "InvoiceService.kt"]))
            .progress(StatusProgress::value("Indexing 62%", 62.))
            .right(StatusBarItem::new("pos", "42:18").mono(true))
    });
    page.demo("Tones", |_, _| {
        StatusBar::new("tones").left(StatusBarItem::new("neutral", "neutral")).right_items(
            [(Tone::Accent, "accent"), (Tone::Success, "success"), (Tone::Warning, "warning"), (Tone::Danger, "danger"), (Tone::Info, "info"), (Tone::Ai, "ai")]
                .map(|(tone, name)| StatusBarItem::new(name, name).tone(tone)),
        )
    });
    page.demo("Clickable items", |_, _| {
        StatusBar::new("clickable")
            .left(StatusBarItem::new("errors", "1 error").icon(IconName::Error).tone(Tone::Danger).tooltip("Open problems").on_click(|_, _, _| {}))
            .right(StatusBarItem::new("branch", "feature/rate-table").icon(IconName::GitBranch).tooltip("Switch branch").on_click(|_, _, _| {}))
    });

    page.heading("Path bar", Some("Module, folder, file and symbol above the editor."));
    page.row(|_, cx| fixtures::shell_card(cx).child(PathBar::new(fixtures::path_segments())));

    page.heading("Editor tabs", Some("Dirty, plain, preview and pinned; close buttons and Delete close tabs here."));
    let tabs = cx.new(|cx| {
        let weak = cx.entity().downgrade();
        EditorTabs::new("gallery-tabs", fixtures::demo_tabs(), cx).on_close(move |id, _, cx| {
            let id = id.clone();
            let _ = weak.update(cx, |strip, cx| {
                let left: Vec<EditorTab> = strip.tabs().iter().filter(|t| t.id != id).cloned().collect();
                strip.set_tabs(if left.is_empty() { fixtures::demo_tabs() } else { left }, cx);
            });
        })
    });
    page.row(move |_, cx| fixtures::shell_card(cx).child(tabs.clone().cached(StyleRefinement::default().w_full().h(px(40.)))));

    page.heading("Dock bars and panels", Some("One open tool window per bar; arrows move between buttons."));
    let tree = fixtures::demo_tree_entity("gallery-tree", cx);
    page.row(move |_, _| {
        div()
            .flex()
            .gap(px(6.))
            .h(px(340.))
            .child(fixtures::dock_bar("gallery-left", DockSide::Left).default_active("files"))
            .child(dock::files_panel("gallery-files", &tree).w(px(256.)))
            .child(div().flex_1())
            .child(fixtures::dock_bar("gallery-right", DockSide::Right).default_active("apollo"))
    });

    page.heading("Problems", Some("Grouped under collapsible files; arrows, Left/Right, Enter; the lightbulb on hover."));
    let problems = cx.new(|cx| ProblemsList::new("gallery-problems", fixtures::demo_problems(), cx).corner_radii(20., 20.));
    page.row(move |_, cx| {
        fixtures::shell_card(cx).h(px(340.)).child(problems.clone().cached(StyleRefinement::default().w_full().h(px(340.))))
    });

    page.heading("Settings layout", Some("Search filters the page tree (fuzzy, highlighted); Apply enables when modified."));
    let settings = lists::models_settings("gallery-settings", None, true, window, cx);
    page.row(move |_, _| div().flex().h(px(560.)).child(settings.clone().cached(StyleRefinement::default().w_full().h(px(560.)))));
}

fn shell_frame(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.note(
        "The whole IDE shell (AppFrame): dock bars, three resizable panels, editor tabs, path bar, code editor, \
         terminal and status bar. Every slot is a cached view: dragging a divider re-renders the frame and only the \
         slots whose size changes; nothing draws while idle.",
    );
    let ide = frame::ide("gallery-ide", frame::FrameDemo::ApolloSession, window, cx);
    page.row(move |_, _| div().h(px(700.)).flex().child(ide.clone().cached(StyleRefinement::default().w_full().h(px(700.)))));
}

fn shell_problems(page: &mut Page, _window: &mut Window, cx: &mut App) {
    let list: Entity<ProblemsList> = cx.new(|cx| ProblemsList::new("perf-problems", fixtures::many_problems(1000), cx).corner_radii(20., 20.));
    page.row(move |_, cx| {
        fixtures::shell_card(cx).h(px(600.)).child(list.clone().cached(StyleRefinement::default().w_full().h(px(600.))))
    });
}

fn shell_tabs(page: &mut Page, _window: &mut Window, cx: &mut App) {
    page.note("Ten strips of 40 open files; each strip is its own cached view, scrolls sideways and keeps its active tab in view.");
    for strip in 0..10usize {
        let tabs = cx.new(|cx| {
            EditorTabs::new(SharedString::from(format!("perf-tabs-{strip}")), fixtures::many_tabs(40), cx)
                .default_active(format!("tab-{}", strip * 4))
        });
        page.row(move |_, cx| fixtures::shell_card(cx).child(tabs.clone().cached(StyleRefinement::default().w_full().h(px(40.)))));
    }
}
