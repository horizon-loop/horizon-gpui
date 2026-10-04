//! Web preview stories `TitleBar/*`, `RunControl/*`, `StatusBar/*`, `StatusBarItem/*`, `PathBar/*`
//! (`horizon-ui/.design-sync/previews/<Comp>.tsx`).

use super::fixtures::{caption, demo_run_control, demo_status_bar, demo_title_bar, path_segments, shell_card, status_path};
use crate::registry::{Story, element_fn};
use gpui::{App, Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_shell::prelude::*;

fn col(gap: f32) -> Div {
    div().flex().flex_col().gap(px(gap)).p(px(16.))
}

// ---- TitleBar ------------------------------------------------------------------------------------------------------

pub const TITLE_MAC_IDLE: Story = Story {
    component: "TitleBar",
    story: "MacIdle",
    width: 1000.,
    height: 114.,
    build: |_, _| element_fn(|_, cx| col(8.).pb(px(32.)).child(caption("mac, idle", cx)).child(demo_title_bar("title"))),
};

pub const TITLE_APOLLO_WORKING: Story = Story {
    component: "TitleBar",
    story: "ApolloWorking",
    width: 1000.,
    height: 114.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(8.).pb(px(32.)).child(caption("mac, Apollo working, Stop key shown", cx)).child(
                TitleBar::new("title")
                    .project("billing")
                    .branch("rate-table")
                    .ai_active(true)
                    .on_stop(|_, _, _| {})
                    .run_widget(demo_run_control("run").status(RunStatus::Running)),
            )
        })
    },
};

pub const TITLE_WINDOWS_BUILDING: Story = Story {
    component: "TitleBar",
    story: "WindowsBuilding",
    width: 1000.,
    height: 114.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(8.).pb(px(32.)).child(caption("windows, building", cx)).child(
                TitleBar::new("title")
                    .project("kotlin-service")
                    .branch("feature/rate-table")
                    .platform(Platform::Windows)
                    .run_widget(demo_run_control("run").status(RunStatus::Building)),
            )
        })
    },
};

pub const TITLE_LINUX_DEBUGGING: Story = Story {
    component: "TitleBar",
    story: "LinuxDebugging",
    width: 1000.,
    height: 114.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(8.).pb(px(32.)).child(caption("linux, debugging", cx)).child(
                TitleBar::new("title")
                    .project("billing-api")
                    .branch("main")
                    .platform(Platform::Linux)
                    .run_widget(demo_run_control("run").status(RunStatus::Debugging).configuration("billing-service")),
            )
        })
    },
};

pub const TITLE_DARK_THEME: Story = Story {
    component: "TitleBar",
    story: "DarkTheme",
    width: 1000.,
    height: 156.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(12.)
                .pb(px(40.))
                .bg(cx.theme().color.canvas)
                .child(demo_title_bar("idle"))
                .child(
                    TitleBar::new("working")
                        .project("billing")
                        .branch("rate-table")
                        .ai_active(true)
                        .on_stop(|_, _, _| {})
                        .run_widget(demo_run_control("run").status(RunStatus::Running)),
                )
        })
    },
};

// ---- RunControl ----------------------------------------------------------------------------------------------------

fn statuses(cx: &App) -> Div {
    col(14.).children([RunStatus::Idle, RunStatus::Running, RunStatus::Debugging, RunStatus::Building].map(|status| {
        let name = status.name();
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.))
            .child(caption(name, cx))
            .child(demo_run_control(name).status(status))
    }))
}

pub const RUN_STATUSES: Story = Story {
    component: "RunControl",
    story: "Statuses",
    width: 274.,
    height: 266.,
    build: |_, _| element_fn(|_, cx| statuses(cx)),
};

pub const RUN_CONFIGURATIONS: Story = Story {
    component: "RunControl",
    story: "Configurations",
    width: 243.,
    height: 142.,
    build: |_, _| {
        element_fn(|_, cx| {
            let configs = ["billing-service", "InvoiceServiceTest", "RateTableTest"];
            let item = |label: &'static str, control: RunControl| {
                div().flex().flex_col().items_start().gap(px(6.)).child(caption(label, cx)).child(control)
            };
            col(14.)
                .child(item("Application configuration", RunControl::new("app").configurations(configs).configuration("billing-service")))
                .child(item(
                    "Test configuration, running",
                    RunControl::new("test").configurations(configs).configuration("RateTableTest").status(RunStatus::Running),
                ))
        })
    },
};

pub const RUN_DARK_THEME: Story = Story {
    component: "RunControl",
    story: "DarkTheme",
    width: 274.,
    height: 282.,
    build: |_, _| element_fn(|_, cx| statuses(cx).pb(px(32.)).bg(cx.theme().color.canvas)),
};

// ---- StatusBar -----------------------------------------------------------------------------------------------------

/// Web `bar`: `overflow-hidden rounded-hz-card`.
fn bar(cx: &App) -> Div {
    div().overflow_hidden().rounded(px(cx.theme().radius.card))
}

fn path_left() -> gpui::AnyElement {
    gpui::IntoElement::into_any_element(status_path("path", &["billing", "InvoiceService.kt"]))
}

fn progress_bar(id: &'static str, progress: StatusProgress) -> StatusBar {
    StatusBar::new(id)
        .left(path_left())
        .right(StatusBarItem::new("pos", "42:18").mono(true))
        .right(StatusBarItem::new("branch", "feature/rate-table").icon(IconName::GitBranch))
        .progress(progress)
}

pub const STATUS_DEFAULT: Story = Story {
    component: "StatusBar",
    story: "Default",
    width: 760.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(12.)
                .child(caption("Path, position, line ending, encoding, indent, branch, Apollo", cx))
                .child(bar(cx).child(demo_status_bar("status")))
        })
    },
};

pub const STATUS_PROGRESS: Story = Story {
    component: "StatusBar",
    story: "Progress",
    width: 760.,
    height: 156.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(12.)
                .child(caption("Indeterminate task", cx))
                .child(bar(cx).child(progress_bar("tests", StatusProgress::indeterminate("Running tests"))))
                .child(caption("Determinate task", cx))
                .child(bar(cx).child(progress_bar("index", StatusProgress::value("Indexing 62%", 62.))))
        })
    },
};

pub const STATUS_CUSTOM_ITEMS: Story = Story {
    component: "StatusBar",
    story: "CustomItems",
    width: 760.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(12.).child(
                bar(cx).child(
                    StatusBar::new("custom")
                        .left(
                            StatusBarItem::new("warnings", "2 warnings")
                                .icon(IconName::Warning)
                                .tone(Tone::Warning)
                                .tooltip("Open problems")
                                .on_click(|_, _, _| {}),
                        )
                        .right(StatusBarItem::new("build", "Build passed").icon(IconName::Success).tone(Tone::Success))
                        .right(StatusBarItem::new("branch", "feature/rate-table").icon(IconName::GitBranch).on_click(|_, _, _| {}))
                        .right(StatusBarItem::new("model", "Apollo · Balanced").icon(IconName::Sparkles).tone(Tone::Ai)),
                ),
            )
        })
    },
};

pub const STATUS_DARK_THEME: Story = Story {
    component: "StatusBar",
    story: "DarkTheme",
    width: 760.,
    height: 104.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(12.)
                .bg(cx.theme().color.canvas)
                .child(bar(cx).child(demo_status_bar("status")))
                .child(bar(cx).child(progress_bar("index", StatusProgress::value("Indexing 62%", 62.))))
        })
    },
};

// ---- StatusBarItem -------------------------------------------------------------------------------------------------

fn tone_items(tones: &[Tone]) -> Vec<StatusBarItem> {
    tones
        .iter()
        .map(|&tone| {
            let name = match tone {
                Tone::Neutral => "neutral",
                Tone::Accent => "accent",
                Tone::Success => "success",
                Tone::Warning => "warning",
                Tone::Danger => "danger",
                Tone::Info => "info",
                Tone::Ai => "ai",
            };
            StatusBarItem::new(name, name).tone(tone)
        })
        .collect()
}

pub const ITEM_TONES: Story = Story {
    component: "StatusBarItem",
    story: "Tones",
    width: 760.,
    height: 86.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(10.).child(caption("Every tone, as items in a status bar", cx)).child(
                bar(cx).child(
                    StatusBar::new("tones")
                        .left(StatusBarItem::new("neutral", "neutral"))
                        .right_items(tone_items(&[Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger, Tone::Info, Tone::Ai])),
                ),
            )
        })
    },
};

pub const ITEM_WITH_ICONS: Story = Story {
    component: "StatusBarItem",
    story: "WithIcons",
    width: 760.,
    height: 86.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(10.).child(caption("Icon + label; clickable items are buttons with a tooltip", cx)).child(
                bar(cx).child(
                    StatusBar::new("icons")
                        .left(
                            StatusBarItem::new("errors", "1 error")
                                .icon(IconName::Error)
                                .tone(Tone::Danger)
                                .tooltip("Open problems")
                                .on_click(|_, _, _| {}),
                        )
                        .right(StatusBarItem::new("pos", "42:18").mono(true))
                        .right(StatusBarItem::new("enc", "UTF-8"))
                        .right(
                            StatusBarItem::new("branch", "feature/rate-table")
                                .icon(IconName::GitBranch)
                                .tooltip("Switch branch")
                                .on_click(|_, _, _| {}),
                        )
                        .right(StatusBarItem::new("agent", "Apollo · idle").icon(IconName::Sparkles).tone(Tone::Ai)),
                ),
            )
        })
    },
};

pub const ITEM_DARK_THEME: Story = Story {
    component: "StatusBarItem",
    story: "DarkTheme",
    width: 760.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(10.).bg(cx.theme().color.canvas).child(
                bar(cx).child(
                    StatusBar::new("dark")
                        .left(StatusBarItem::new("warnings", "2 warnings").icon(IconName::Warning).tone(Tone::Warning))
                        .right_items(tone_items(&[Tone::Accent, Tone::Success, Tone::Danger, Tone::Info, Tone::Ai])),
                ),
            )
        })
    },
};

// ---- PathBar -------------------------------------------------------------------------------------------------------

pub const PATH_DEFAULT: Story = Story {
    component: "PathBar",
    story: "Default",
    width: 560.,
    height: 94.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(12.)
                .pb(px(24.))
                .child(caption("Module › folder › class › function", cx))
                .child(shell_card(cx).child(PathBar::new(path_segments())))
        })
    },
};

pub const PATH_VARIANTS: Story = Story {
    component: "PathBar",
    story: "Variants",
    width: 560.,
    height: 160.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(12.)
                .pb(px(24.))
                .child(caption("Test file", cx))
                .child(shell_card(cx).child(PathBar::new([
                    PathSegment::new("billing").kind(FileKind::Module),
                    PathSegment::new("test").kind(FileKind::Folder),
                    PathSegment::new("InvoiceServiceTest.kt").kind(FileKind::Kotlin),
                    PathSegment::new("missing rate throws"),
                ])))
                .child(caption("Config file, custom icon on the last segment", cx))
                .child(shell_card(cx).child(PathBar::new([
                    PathSegment::new("kotlin-service").kind(FileKind::Module),
                    PathSegment::new("config").kind(FileKind::Folder),
                    PathSegment::new("rates.json").kind(FileKind::Json),
                    PathSegment::new("EUR").icon(IconName::Hash),
                ])))
        })
    },
};

pub const PATH_DARK_THEME: Story = Story {
    component: "PathBar",
    story: "DarkTheme",
    width: 560.,
    height: 76.,
    build: |_, _| {
        element_fn(|_, cx| {
            col(12.).pb(px(32.)).bg(cx.theme().color.canvas).child(shell_card(cx).child(PathBar::new(path_segments())))
        })
    },
};
