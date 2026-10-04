//! Fixtures shared by the shell stories and the gallery section: the web components' demo data
//! (`horizon-ui/src/components/shell/fixtures.ts`, `data/Tree.tsx` `DEFAULT_NODES`) and the preview
//! files' constants. The section includes this file with `#[path]` (the stories module is private to
//! `crate::stories`).

#![allow(dead_code)]

use gpui::{AnyElement, App, AppContext, Div, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, px};
use horizon_core::infra::field::FieldSize;
use horizon_core::prelude::*;
use horizon_navigation::{BreadcrumbItem, Breadcrumbs, BreadcrumbsSize};
use horizon_shell::prelude::*;
use horizon_tables::{Tree, TreeNode, VcsStatus};

/// Web caption: `text-hz-xs text-hz-fg-subtle`.
pub fn caption(text: &'static str, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .text_size(px(theme.text.xs.size))
        .line_height(px(theme.text.xs.line_height))
        .text_color(theme.color.fg_subtle)
        .child(text)
}

/// Web `shell` story wrapper: `overflow-hidden rounded-hz-tray bg-hz-surface shadow-hz-2`.
pub fn shell_card(cx: &App) -> Surface {
    let theme = cx.theme();
    Surface::on(div().flex().flex_col().overflow_hidden(), theme.depth.elevation_on(2, theme.oklch.surface), theme.radius.tray)
}

/// `DEMO_STRIPE_LEFT`.
pub fn stripe_left() -> (Vec<StripeItem>, Vec<StripeItem>) {
    (
        vec![
            StripeItem::new("files", "Files", IconName::FolderTree),
            StripeItem::new("history", "History", IconName::GitCommit),
            StripeItem::new("outline", "Outline", IconName::Tree),
        ],
        vec![
            StripeItem::new("console", "Console", IconName::Terminal),
            StripeItem::new("issues", "Issues", IconName::Warning).badge(3),
        ],
    )
}

/// `DEMO_STRIPE_RIGHT`.
pub fn stripe_right() -> (Vec<StripeItem>, Vec<StripeItem>) {
    (
        vec![
            StripeItem::new("apollo", "Apollo", IconName::Sparkles),
            StripeItem::new("database", "Database", IconName::Database),
            StripeItem::new("build", "Build", IconName::Build),
        ],
        vec![StripeItem::new("notifications", "Notifications", IconName::Bell).badge(2)],
    )
}

pub fn dock_bar(id: &'static str, side: DockSide) -> DockBar {
    let (top, bottom) = if side == DockSide::Left { stripe_left() } else { stripe_right() };
    DockBar::new(id).side(side).top(top).bottom(bottom)
}

/// `DEMO_TABS`.
pub fn demo_tabs() -> Vec<EditorTab> {
    vec![
        EditorTab::new("invoice", "InvoiceService.kt").kind(FileKind::Kotlin).dirty(true),
        EditorTab::new("rates", "RateTable.kt").kind(FileKind::Kotlin),
        EditorTab::new("json", "rates.json").kind(FileKind::Json).preview(true),
        EditorTab::new("readme", "README.md").kind(FileKind::Md).pinned(true),
    ]
}

/// The AppFrame preview's `TABS` (no pinned tab).
pub fn frame_tabs() -> Vec<EditorTab> {
    demo_tabs().into_iter().take(3).collect()
}

/// `PathBar` `DEFAULT_SEGMENTS`.
pub fn path_segments() -> Vec<PathSegment> {
    vec![
        PathSegment::new("billing").kind(FileKind::Module),
        PathSegment::new("service").kind(FileKind::Folder),
        PathSegment::new("InvoiceService").kind(FileKind::Kotlin),
        PathSegment::new("post()"),
    ]
}

/// `DEMO_PROBLEMS`: 7 problems across 3 files.
pub fn demo_problems() -> Vec<Problem> {
    use Severity::*;
    vec![
        Problem::new("p1", Error, "Cannot find 'lookup' in RateTable", "InvoiceService.kt", 9).column(26).source("compiler").quick_fix("Import RateTable.lookup"),
        Problem::new("p2", Error, "Type mismatch: expected Money, found Long", "InvoiceService.kt", 11).column(17).source("compiler"),
        Problem::new("p3", Warning, "Variable 'amount' is used only once", "InvoiceService.kt", 11).column(13).source("lint").quick_fix("Use the value directly"),
        Problem::new("p4", Warning, "Missing @param for 'currency' in the doc comment", "InvoiceService.kt", 7).column(5).source("lint"),
        Problem::new("p5", Error, "Unexpected token in JSON at line 14", "rates.json", 14).column(5).source("schema"),
        Problem::new("p6", Warning, "Duplicate key \"EUR\"", "rates.json", 9).column(5).source("schema"),
        Problem::new("p7", Warning, "Function 'refresh' is too long (62 lines)", "RateTable.kt", 31).column(5).source("lint").quick_fix("Split into smaller functions"),
    ]
}

/// The ProblemsList preview's `FLAT`: one of each severity.
pub fn flat_problems() -> Vec<Problem> {
    use Severity::*;
    vec![
        Problem::new("e", Error, "Cannot find 'lookup' in RateTable", "InvoiceService.kt", 9).column(28).source("compiler").quick_fix("Import RateTable.lookup"),
        Problem::new("w", Warning, "Variable is never reassigned", "InvoiceService.kt", 9).column(13).source("lint"),
        Problem::new("i", Info, "Consider extracting a constant", "RateTable.kt", 31),
        Problem::new("h", Hint, "Redundant qualifier name", "RateTable.kt", 44).column(9),
    ]
}

/// `count` generated problems over `count / 25` files (the perf case).
pub fn many_problems(count: usize) -> Vec<Problem> {
    const MESSAGES: [&str; 6] = [
        "Cannot find 'lookup' in RateTable",
        "Type mismatch: expected Money, found Long",
        "Variable 'amount' is used only once",
        "Unexpected token in JSON",
        "Function 'refresh' is too long (62 lines)",
        "Redundant qualifier name",
    ];
    const SEVERITY: [Severity; 4] = [Severity::Error, Severity::Warning, Severity::Info, Severity::Hint];
    const SOURCES: [&str; 3] = ["compiler", "lint", "schema"];
    (0..count)
        .map(|i| {
            let file = format!("Module{:02}/File{:03}.kt", i / 250, i / 25);
            let p = Problem::new(format!("gen-{i}"), SEVERITY[i % 4], MESSAGES[i % 6], file, (i % 400) as u32 + 1)
                .column((i % 40) as u32 + 1)
                .source(SOURCES[i % 3]);
            if i % 5 == 0 { p.quick_fix("Apply the suggested fix") } else { p }
        })
        .collect()
}

/// `count` open files (the perf case).
pub fn many_tabs(count: usize) -> Vec<EditorTab> {
    const EXT: [(&str, FileKind); 5] =
        [("kt", FileKind::Kotlin), ("ts", FileKind::Ts), ("rs", FileKind::Rust), ("json", FileKind::Json), ("md", FileKind::Md)];
    (0..count)
        .map(|i| {
            let (ext, kind) = EXT[i % EXT.len()];
            EditorTab::new(format!("tab-{i}"), format!("File{i:02}.{ext}"))
                .kind(kind)
                .dirty(i % 7 == 3)
                .preview(i % 11 == 5)
                .pinned(i < 2)
        })
        .collect()
}

const P: &str = "kotlin-service/src/main/kotlin/com/horizonloop/billing";

/// Web `Tree` `DEFAULT_NODES` / `DEFAULT_EXPANDED` / `DEFAULT_SELECTED` (the DockPanel demo body).
pub fn demo_tree() -> (Vec<TreeNode>, Vec<&'static str>, String) {
    let file = |name: &str, kind: FileKind| TreeNode::new(format!("{P}/{name}"), name.to_owned()).kind(kind);
    let nodes = vec![TreeNode::new("kotlin-service", "kotlin-service").kind(FileKind::Module).children([
        TreeNode::new("kotlin-service/src", "src").kind(FileKind::Folder).children([
            TreeNode::new("kotlin-service/src/main", "main").kind(FileKind::Folder).children([
                TreeNode::new("kotlin-service/src/main/kotlin", "kotlin").kind(FileKind::SourceFolder).children([
                    file("Application.kt", FileKind::Kotlin),
                    file("InvoiceService.kt", FileKind::Kotlin).status(VcsStatus::Modified),
                    file("PaymentGateway.kt", FileKind::Kotlin).status(VcsStatus::Added),
                    file("LegacyClient.kt", FileKind::Kotlin).status(VcsStatus::Deleted),
                ]),
                TreeNode::new("kotlin-service/src/main/resources", "resources").kind(FileKind::Resources).children([
                    TreeNode::new("kotlin-service/src/main/resources/application.yaml", "application.yaml").kind(FileKind::Yaml),
                ]),
            ]),
            TreeNode::new("kotlin-service/src/test", "test").kind(FileKind::TestFolder).children([
                TreeNode::new("kotlin-service/src/test/InvoiceServiceTest.kt", "InvoiceServiceTest.kt")
                    .kind(FileKind::Kotlin)
                    .status(VcsStatus::Conflict),
            ]),
        ]),
        TreeNode::new("kotlin-service/build", "build")
            .kind(FileKind::Folder)
            .status(VcsStatus::Ignored)
            .children([TreeNode::new("kotlin-service/build/classes", "classes").kind(FileKind::Folder)]),
        TreeNode::new("kotlin-service/build.config", "build.config").kind(FileKind::Config),
        TreeNode::new("kotlin-service/README.md", "README.md").kind(FileKind::Md),
    ])];
    let expanded = vec![
        "kotlin-service",
        "kotlin-service/src",
        "kotlin-service/src/main",
        "kotlin-service/src/main/kotlin",
        "kotlin-service/src/main/resources",
    ];
    (nodes, expanded, format!("{P}/InvoiceService.kt"))
}

pub fn demo_tree_entity(id: &'static str, cx: &mut App) -> Entity<Tree> {
    let (nodes, expanded, selected) = demo_tree();
    cx.new(|cx| Tree::new(id, nodes, cx).default_expanded(expanded).default_selected(selected))
}

/// The web StatusBar's default left: the breadcrumb path.
pub fn status_path(id: &'static str, items: &[&'static str]) -> Breadcrumbs {
    Breadcrumbs::new(id).max_items(5).size(BreadcrumbsSize::Sm).items(items.iter().map(|&label| BreadcrumbItem::new(label)))
}

/// The web StatusBar demo: path, position, line ending, encoding, indent, branch and the Apollo status.
pub fn demo_status_bar(id: &'static str) -> StatusBar {
    use horizon_data::{DotStatus, StatusDot};
    StatusBar::new(id)
        .left(status_path("path", &["kotlin-service", "billing", "InvoiceService.kt"]))
        .right(StatusBarItem::new("pos", "42:18").mono(true))
        .right(StatusBarItem::new("eol", "LF"))
        .right(StatusBarItem::new("enc", "UTF-8"))
        .right(StatusBarItem::new("indent", "4 spaces"))
        .right(StatusBarItem::new("branch", "feature/rate-table").icon(IconName::GitBranch))
        .right(StatusBarItem::new("agent", "Apollo · idle").icon_element(StatusDot::new(DotStatus::Idle).pulse(false)))
}

/// The web TitleBar demo (project, branch, the default RunControl).
pub fn demo_title_bar(id: &'static str) -> TitleBar {
    TitleBar::new(id).project("kotlin-service").branch("feature/rate-table").run_widget(demo_run_control("run"))
}

/// `DEFAULT_CONFIGURATIONS`, "InvoiceServiceTest" selected.
pub fn demo_run_control(id: &'static str) -> RunControl {
    RunControl::new(id).configurations(["InvoiceServiceTest", "RateTableTest", "Application"])
}

/// The SettingsLayout demo page (web `ModelsForm`), its stateful controls created once.
pub struct ModelsForm {
    model: Entity<horizon_fields::Select>,
    temperature: Entity<horizon_choice::Slider>,
    context: Entity<horizon_fields::NumberField>,
}

impl ModelsForm {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        use horizon_fields::SelectOption;
        let model = cx.new(|cx| {
            horizon_fields::Select::new("default-model", cx)
                .options([
                    SelectOption::new("fast", "Apollo Fast").description("Quick edits"),
                    SelectOption::new("balanced", "Apollo Balanced").description("Everyday work"),
                    SelectOption::new("deep", "Apollo Deep").description("Hard problems"),
                ])
                .default_value("balanced")
        });
        let temperature = cx.new(|cx| {
            horizon_choice::Slider::new(cx).min(0.).max(2.).step(0.1).value(vec![0.7]).aria_label("Temperature")
        });
        let context = cx.new(|cx| {
            horizon_fields::NumberField::new("context-size", window, cx)
                .default_value(32.)
                .min(4.)
                .max(200.)
                .step(4.)
                .unit("K tokens")
        });
        let _ = FieldSize::Md;
        ModelsForm { model, temperature, context }
    }

    pub fn render(&self, cx: &App) -> AnyElement {
        use horizon_choice::Switch;
        use horizon_fields::FormField;
        let _ = cx;
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .max_w(px(512.))
            .child(FormField::new().label("Default model").hint("Used for new conversations").child(self.model.clone()))
            .child(FormField::new().label("Temperature").hint("Lower is more precise").child(self.temperature.clone()))
            .child(FormField::new().label("Context size").hint("Tokens sent with each request").child(self.context.clone()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(12.))
                    .pt(px(4.))
                    .child(Switch::new("ctx-files").checked(true).label("Include open files as context"))
                    .child(Switch::new("stream").checked(true).label("Stream responses"))
                    .child(Switch::new("ask").checked(false).label("Ask before running commands")),
            )
            .into_any_element()
    }
}

/// The SettingsLayout preview's `EditorGeneral` page.
pub fn editor_general_page() -> AnyElement {
    use horizon_actions::{SegmentedControl, SegmentedOption};
    use horizon_choice::Switch;
    use horizon_fields::FormField;
    div()
        .flex()
        .flex_col()
        .gap(px(24.))
        .max_w(px(576.))
        .child(
            FormField::new().label("Indent").hint("Applied to new files").child(
                SegmentedControl::new(
                    "indent",
                    [SegmentedOption::new("2", "2 spaces"), SegmentedOption::new("4", "4 spaces"), SegmentedOption::new("tab", "Tabs")],
                )
                .default_value("4")
                .aria_label("Indent"),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(12.))
                .child(Switch::new("line-numbers").size(Size::Sm).checked(true).label("Show line numbers"))
                .child(Switch::new("minimap").size(Size::Sm).checked(true).label("Show minimap"))
                .child(Switch::new("wrap").size(Size::Sm).checked(false).label("Wrap long lines"))
                .child(Switch::new("format").size(Size::Sm).checked(true).label("Format on save")),
        )
        .into_any_element()
}

pub fn shared(text: &'static str) -> SharedString {
    text.into()
}
