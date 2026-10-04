//! Web preview stories `AppFrame/*` (`horizon-ui/.design-sync/previews/AppFrame.tsx`). The code editor
//! and terminal need the `editor` feature and the Apollo chat panel the `chat` feature; without them those slots show
//! a placeholder line. Also the gallery's IDE demo and the perf case (`shell-frame`) build on [`ide`].

use super::dock::{demo_terminal, files_panel, fill};
use super::fixtures::{demo_problems, demo_run_control, demo_status_bar, demo_tabs, demo_tree_entity, frame_tabs, path_segments, status_path};
use crate::registry::{Story, element_fn};
use gpui::{AnyView, App, AppContext, Entity, IntoElement, ParentElement, StyleRefinement, Styled, WeakEntity, Window, div, px};
use horizon_core::prelude::*;
use horizon_shell::prelude::*;

/// The preview's `SOURCE`, highlighted, with a modified line 5 and an added ghost line 6.
#[cfg(feature = "editor")]
fn frame_lines() -> Vec<horizon_editor::CodeLine> {
    use horizon_editor::{CodeLine, VcsMarker, code_lines};
    const SOURCE: &str = "package billing.service\n\nclass InvoiceService(private val rateTable: RateTable) {\n    fun post(invoice: Invoice): Receipt {\n        val rate = rateTable.lookup(invoice.currency)\n            \n        val total = invoice.lines.sumOf { it.minor } * rate\n        return ledger.record(invoice.id, total)\n    }\n\n    fun refund(receipt: Receipt) = ledger.reverse(receipt)\n}";
    code_lines(SOURCE, horizon_text::Language::Kotlin)
        .into_iter()
        .enumerate()
        .map(|(i, line): (usize, CodeLine)| match i {
            4 => line.marker(VcsMarker::Modified),
            5 => line.ghost("?: throw MissingRateException()").marker(VcsMarker::Added),
            _ => line,
        })
        .collect()
}

/// What the editor area shows.
#[derive(Clone, Copy, PartialEq)]
pub enum EditorDemo {
    /// The web CodeEditor demo (caret 11, breakpoint 8, ghost line).
    Default,
    /// The preview's `LINES`, caret on 6 with an "Apollo" inline hint.
    Apollo,
    /// The preview's `LINES`, nothing else.
    Plain,
}

#[cfg(feature = "editor")]
fn code_editor(demo: EditorDemo, cx: &mut App) -> AnyView {
    use horizon_editor::CodeEditor;
    cx.new(|cx| {
        let editor = CodeEditor::new("code", cx);
        match demo {
            EditorDemo::Default => editor
                .lines(horizon_editor::demo::code())
                .caret_line(horizon_editor::demo::CARET_LINE)
                .default_breakpoints(horizon_editor::demo::BREAKPOINTS),
            EditorDemo::Apollo => editor.lines(frame_lines()).caret_line(6).inline_hint(6, |_, _| {
                Badge::new("Apollo").tone(Tone::Ai).size(BadgeSize::Sm).icon(IconName::Sparkles)
            }),
            EditorDemo::Plain => editor.lines(frame_lines()),
        }
    })
    .into()
}

#[cfg(not(feature = "editor"))]
fn code_editor(_demo: EditorDemo, cx: &mut App) -> AnyView {
    cx.new(|_| FramePane::new(|_, _| div().p(px(16.)).child("CodeEditor (build with the `editor` feature)"))).into()
}

/// The editor area: tabs (cached, 40px), the path bar and the code editor.
pub fn editor_area(tabs: Vec<EditorTab>, demo: EditorDemo, cx: &mut App) -> (AnyView, Entity<EditorTabs>) {
    let strip = cx.new(|cx| {
        let strip = EditorTabs::new("files", tabs, cx);
        let first = strip.tabs().first().map(|t| t.id.clone());
        match first {
            Some(first) => strip.default_active(first),
            None => strip,
        }
    });
    let code = code_editor(demo, cx);
    let tabs = strip.clone();
    let view = cx.new(move |_| {
        FramePane::new(move |_, _| {
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(tabs.clone().cached(StyleRefinement::default().w_full().h(px(40.)).flex_none()))
                .child(PathBar::new(path_segments()))
                .child(div().flex().flex_col().flex_1().min_h_0().child(code.clone()))
        })
    });
    (view.into(), strip)
}

/// The preview's `ApolloPanel`: two chat messages.
#[cfg(feature = "chat")]
fn apollo_body() -> gpui::AnyElement {
    use horizon_chat::prelude::*;
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(14.))
        .child(
            ChatMessage::new(ChatMessageData::user(
                "u",
                "Refactor post() to use RateTable.lookup and fail fast on a missing rate.",
            ))
            .assistant_name("Apollo"),
        )
        .child(
            ChatMessage::new(ChatMessageData::assistant("a").content(
                "Moved the lookup into RateTable; waiting on the test run before I touch the ledger.",
            ))
            .assistant_name("Apollo"),
        )
        .into_any_element()
}

#[cfg(not(feature = "chat"))]
fn apollo_body() -> gpui::AnyElement {
    div().p(px(14.)).child("Apollo chat (build with the `chat` feature)").into_any_element()
}

fn pane<E: IntoElement>(cx: &mut Context<AppFrame>, render: impl Fn(&mut Window, &mut App) -> E + 'static) -> AnyView {
    cx.new(|_| FramePane::new(render)).into()
}

use gpui::Context;

/// Which preview frame to build.
#[derive(Clone, Copy, PartialEq)]
pub enum FrameDemo {
    ApolloSession,
    Defaults,
    IssuesDocked,
}

/// The IDE frame of the preview `demo` (also the gallery demo and the perf case).
pub fn ide(id: &'static str, demo: FrameDemo, _window: &mut Window, cx: &mut App) -> Entity<AppFrame> {
    let tree = demo_tree_entity("tree", cx);
    let (editor, _) = match demo {
        FrameDemo::ApolloSession => editor_area(frame_tabs(), EditorDemo::Apollo, cx),
        FrameDemo::Defaults => editor_area(demo_tabs(), EditorDemo::Default, cx),
        FrameDemo::IssuesDocked => editor_area(frame_tabs(), EditorDemo::Plain, cx),
    };
    let terminal = demo_terminal("term", cx);
    let problems = cx.new(|cx| ProblemsList::new("problems", demo_problems(), cx).corner_radii(0., 14.));
    cx.new(|cx| {
        let weak: WeakEntity<AppFrame> = cx.entity().downgrade();
        let frame = AppFrame::new(id, cx).editor(editor);
        match demo {
            FrameDemo::ApolloSession => {
                let (left_slot, right_slot, bottom_slot) =
                    (AppFrame::slot(&weak, PanelSlot::Left), AppFrame::slot(&weak, PanelSlot::Right), AppFrame::slot(&weak, PanelSlot::Bottom));
                let left = pane(cx, move |_, _| {
                    let slot = left_slot.clone();
                    DockPanel::new("files", "Files").flush(true).on_hide(move |w, cx| slot.hide(w, cx)).child(tree.clone())
                });
                let right = pane(cx, move |_, _| {
                    let slot = right_slot.clone();
                    DockPanel::new("apollo", "Apollo").flush(true).on_hide(move |w, cx| slot.hide(w, cx)).child(apollo_body())
                });
                let bottom = pane(cx, move |_, _| {
                    let slot = bottom_slot.clone();
                    DockPanel::new("run", "Run")
                        .flush(true)
                        .tabs([DockPanelTab::new("console", "Console"), DockPanelTab::new("issues", "Issues").count(3)])
                        .default_active_tab("console")
                        .on_hide(move |w, cx| slot.hide(w, cx))
                        .child(fill(terminal.clone()))
                });
                let title = pane(cx, |_, _| TitleBar::new("title").project("kotlin-service").branch("feature/rate-table"));
                let status = pane(cx, |_, _| {
                    use horizon_data::{DotStatus, StatusDot};
                    StatusBar::new("status")
                        .left(status_path("path", &["kotlin-service", "billing", "InvoiceService.kt"]))
                        .right(StatusBarItem::new("pos", "6:13").mono(true))
                        .right(StatusBarItem::new("enc", "UTF-8"))
                        .right(StatusBarItem::new("branch", "feature/rate-table").icon(IconName::GitBranch))
                        .right(
                            StatusBarItem::new("agent", "Apollo · working")
                                .icon_element(StatusDot::new(DotStatus::Ai).pulse(false))
                                .tone(Tone::Ai),
                        )
                });
                frame
                    .left_width(240.)
                    .right_width(360.)
                    .bottom_height(200.)
                    .title_bar(title)
                    .status_bar(status)
                    .left(left, cx)
                    .right(right, cx)
                    .bottom(bottom, cx)
                    .default_right_open(true, cx)
                    .default_bottom_open(true, cx)
            }
            FrameDemo::Defaults => {
                let left_slot = AppFrame::slot(&weak, PanelSlot::Left);
                let left = pane(cx, move |_, _| {
                    let slot = left_slot.clone();
                    let _ = &slot;
                    files_panel("files", &tree).flush(true)
                });
                let right_slot = AppFrame::slot(&weak, PanelSlot::Right);
                let right = pane(cx, move |_, cx| {
                    let slot = right_slot.clone();
                    let theme = cx.theme();
                    let (md, muted) = (theme.text.md, theme.color.fg_muted);
                    DockPanel::new("apollo", "Apollo").flush(true).on_hide(move |w, cx| slot.hide(w, cx)).child(
                        div().p(px(14.)).text_size(px(md.size)).line_height(px(md.line_height)).text_color(muted).child(
                            "Ask Apollo about the code in the editor. Pass a `right` panel to put your own chat here.",
                        ),
                    )
                });
                let bottom_slot = AppFrame::slot(&weak, PanelSlot::Bottom);
                let issues_slot = bottom_slot.clone();
                let console = pane(cx, move |_, _| {
                    let slot = bottom_slot.clone();
                    DockPanel::new("console", "Console").flush(true).on_hide(move |w, cx| slot.hide(w, cx)).child(fill(terminal.clone()))
                });
                let issues_list = problems.clone();
                let issues = pane(cx, move |_, _| {
                    let slot = issues_slot.clone();
                    DockPanel::new("issues", "Issues").flush(true).on_hide(move |w, cx| slot.hide(w, cx)).child(fill(issues_list.clone()))
                });
                let title = pane(cx, |_, _| super::fixtures::demo_title_bar("title"));
                let status = pane(cx, |_, _| demo_status_bar("status"));
                let _ = demo_run_control;
                frame
                    .title_bar(title)
                    .status_bar(status)
                    .left(left, cx)
                    .right(right, cx)
                    .bottom_tool_panel(BottomTool::Console, console, cx)
                    .bottom_tool_panel(BottomTool::Issues, issues, cx)
                    .stripe_badge("issues", 3, cx)
                    .stripe_badge("notifications", 2, cx)
            }
            FrameDemo::IssuesDocked => {
                let bottom_slot = AppFrame::slot(&weak, PanelSlot::Bottom);
                let bottom = pane(cx, move |_, _| {
                    let slot = bottom_slot.clone();
                    DockPanel::new("issues", "Issues").flush(true).on_hide(move |w, cx| slot.hide(w, cx)).child(fill(problems.clone()))
                });
                let title = pane(cx, |_, _| TitleBar::new("title").project("kotlin-service").branch("feature/rate-table"));
                let status = pane(cx, |_, _| {
                    StatusBar::new("status")
                        .left(StatusBarItem::new("errors", "3 errors").icon(IconName::Error).tone(Tone::Danger))
                        .right(StatusBarItem::new("pos", "9:28").mono(true))
                        .right(StatusBarItem::new("branch", "feature/rate-table").icon(IconName::GitBranch))
                });
                frame
                    .bottom_height(240.)
                    .title_bar(title)
                    .status_bar(status)
                    .bottom(bottom, cx)
                    .default_bottom_open(true, cx)
                    .default_bottom_tool(BottomTool::Issues, cx)
            }
        }
    })
}

fn story(demo: FrameDemo, window: &mut Window, cx: &mut App) -> crate::registry::ElementFn {
    let frame = ide("ide", demo, window, cx);
    element_fn(move |_, _| div().h(px(740.)).flex().flex_col().child(frame.clone()))
}

pub const APOLLO_SESSION: Story = Story {
    component: "AppFrame",
    story: "ApolloSession",
    width: 1200.,
    height: 740.,
    build: |window, cx| story(FrameDemo::ApolloSession, window, cx),
};

pub const DEFAULTS: Story = Story {
    component: "AppFrame",
    story: "Defaults",
    width: 1200.,
    height: 740.,
    build: |window, cx| story(FrameDemo::Defaults, window, cx),
};

pub const ISSUES_DOCKED: Story = Story {
    component: "AppFrame",
    story: "IssuesDocked",
    width: 1200.,
    height: 740.,
    build: |window, cx| story(FrameDemo::IssuesDocked, window, cx),
};

pub const DARK_THEME: Story = Story {
    component: "AppFrame",
    story: "DarkTheme",
    width: 1200.,
    height: 740.,
    build: |window, cx| {
        let frame = ide("ide", FrameDemo::ApolloSession, window, cx);
        element_fn(move |_, cx| div().h(px(740.)).flex().flex_col().bg(cx.theme().color.canvas).child(frame.clone()))
    },
};
