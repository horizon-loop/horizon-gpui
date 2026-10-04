//! Demo data shared by the tables stories and the tables gallery section (the section includes this file with
//! `#[path]`): the web preview `RUNS` / `COLUMNS` (`.design-sync/previews/DataGrid.tsx`), the project and VCS trees
//! (`Tree.tsx`), and generators for the large perf cases.

#![allow(dead_code)]

use gpui::{IntoElement, ParentElement, SharedString, Styled, div, px};
use horizon_core::prelude::*;
use horizon_data::prelude::*;
use horizon_tables::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Passing,
    Failing,
    Running,
    Flaky,
}

impl RunStatus {
    pub fn name(self) -> &'static str {
        match self {
            RunStatus::Passing => "passing",
            RunStatus::Failing => "failing",
            RunStatus::Running => "running",
            RunStatus::Flaky => "flaky",
        }
    }

    fn tone(self) -> Tone {
        match self {
            RunStatus::Passing => Tone::Success,
            RunStatus::Failing => Tone::Danger,
            RunStatus::Running => Tone::Accent,
            RunStatus::Flaky => Tone::Warning,
        }
    }
}

/// Web `Run`.
#[derive(Clone, Debug)]
pub struct Run {
    pub id: SharedString,
    pub name: SharedString,
    pub status: RunStatus,
    pub ms: u32,
    pub owner: SharedString,
    pub updated: SharedString,
}

impl GridRow for Run {
    fn id(&self) -> SharedString {
        self.id.clone()
    }
}

fn run(id: &str, name: &str, status: RunStatus, ms: u32, owner: &str, updated: &str) -> Run {
    Run {
        id: SharedString::from(id.to_owned()),
        name: SharedString::from(name.to_owned()),
        status,
        ms,
        owner: SharedString::from(owner.to_owned()),
        updated: SharedString::from(updated.to_owned()),
    }
}

/// Web preview `RUNS` (8 rows).
pub fn runs() -> Vec<Run> {
    use RunStatus::*;
    vec![
        run("r1", "InvoiceServiceTest", Passing, 1240, "Ada Lovelace", "2 min ago"),
        run("r2", "PaymentGatewayTest", Failing, 3870, "Grace Hopper", "4 min ago"),
        run("r3", "LedgerMigrationTest", Running, 920, "Alan Turing", "just now"),
        run("r4", "AuthTokenRefreshTest", Passing, 410, "Edsger Dijkstra", "11 min ago"),
        run("r5", "WebhookRetryTest", Flaky, 2210, "Barbara Liskov", "18 min ago"),
        run("r6", "CurrencyRoundingTest", Passing, 160, "Donald Knuth", "26 min ago"),
        run("r7", "RateTableTest", Failing, 780, "Grace Hopper", "1 h ago"),
        run("r8", "ReportExportTest", Passing, 5120, "Ada Lovelace", "1 h ago"),
    ]
}

/// `count` generated runs with stable ids (`run-<n>`), for the perf cases.
pub fn many_runs(count: usize) -> Vec<Run> {
    use RunStatus::*;
    const NAMES: [&str; 12] = [
        "InvoiceService", "PaymentGateway", "LedgerMigration", "AuthTokenRefresh", "WebhookRetry", "CurrencyRounding",
        "RateTable", "ReportExport", "RateLimiter", "SchemaValidation", "CacheEviction", "AuditTrail",
    ];
    const OWNERS: [&str; 6] = ["Ada Lovelace", "Grace Hopper", "Alan Turing", "Edsger Dijkstra", "Barbara Liskov", "Donald Knuth"];
    const STATUS: [RunStatus; 7] = [Passing, Passing, Failing, Passing, Running, Flaky, Passing];
    (0..count)
        .map(|i| {
            let ms = ((i * 7919 + 131) % 6000) as u32 + 40;
            Run {
                id: SharedString::from(format!("run-{i}")),
                name: SharedString::from(format!("{}Test{}", NAMES[i % NAMES.len()], i / NAMES.len())),
                status: STATUS[i % STATUS.len()],
                ms,
                owner: SharedString::new_static(OWNERS[(i / 3) % OWNERS.len()]),
                updated: SharedString::from(format!("{} min ago", (i * 13) % 59 + 1)),
            }
        })
        .collect()
}

/// Web `fmt`: `1.24 s` from 1,000 ms, else `920 ms`.
pub fn duration(ms: u32) -> SharedString {
    if ms >= 1000 { format!("{:.2} s", ms as f64 / 1000.).into() } else { format!("{ms} ms").into() }
}

/// Web preview `COLUMNS`.
pub fn run_columns() -> Vec<Column<Run>> {
    vec![
        Column::new("name", "Test", |r: &Run| r.name.clone()).sortable(true).mono(true).min_width(180.),
        Column::new("status", "Status", |r: &Run| SharedString::new_static(r.status.name()))
            .sortable(true)
            .width(110.)
            .render(|r: &Run, _, _| Badge::new(r.status.name()).tone(r.status.tone())),
        Column::new("ms", "Duration", |r: &Run| r.ms)
            .sortable(true)
            .align(ColumnAlign::Right)
            .mono(true)
            .width(120.)
            .render(|r: &Run, _, _| div().child(duration(r.ms))),
        Column::new("owner", "Owner", |r: &Run| r.owner.clone()).sortable(true).min_width(150.).render(|r: &Run, _, _| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w_0()
                .child(Avatar::new(r.owner.clone()).size(AvatarSize::S20))
                .child(div().min_w_0().truncate().child(r.owner.clone()))
                .into_any_element()
        }),
        Column::new("updated", "Updated", |r: &Run| r.updated.clone()).width(110.),
    ]
}

/// Web preview `CONFIG` (ChangeTable).
pub fn config_changes() -> Vec<DiffRow> {
    vec![
        DiffRow::new("1", "replicas", "2", "4", Change::Modified),
        DiffRow::new("2", "timeout", "30s", "45s", Change::Modified),
        DiffRow::new("3", "retry.backoff", "-", "exponential", Change::Added),
        DiffRow::new("4", "feature.legacyAuth", "true", "-", Change::Removed),
        DiffRow::new("5", "region", "eu-west", "eu-west", Change::Unchanged),
        DiffRow::new("6", "log.level", "info", "debug", Change::Modified),
    ]
}

/// Web preview `RESOURCES` (ResourceTable).
pub fn resources() -> Vec<ResourceRow> {
    use ResourceStatus::*;
    vec![
        ResourceRow::new("a", "billing-api", "service", Ok, "3 min ago").size("212 MB"),
        ResourceRow::new("b", "ledger-db", "database", Syncing, "just now").size("4.8 GB"),
        ResourceRow::new("c", "invoice-worker", "worker", Warning, "12 min ago").size("96 MB"),
        ResourceRow::new("d", "payment-gateway", "service", Error, "27 min ago").size("140 MB"),
        ResourceRow::new("e", "report-exports", "bucket", Ok, "1 h ago").size("18.2 GB"),
        ResourceRow::new("f", "audit-stream", "queue", Syncing, "just now"),
        ResourceRow::new("g", "web-console", "static site", Ok, "2 h ago").size("8 MB"),
    ]
}

/// Web preview `SERVICE` (PropertyGrid).
pub fn service() -> Vec<PropertyRow> {
    vec![
        PropertyRow::new("Name", "billing-service").group("General").editable(true),
        PropertyRow::new("Type", "Web service").group("General"),
        PropertyRow::new("Visibility", "Internal").group("General"),
        PropertyRow::new("Heap", "2.4 GB").mono(true).group("Runtime"),
        PropertyRow::new("Threads", "128").mono(true).group("Runtime"),
        PropertyRow::new("GC", "Concurrent").group("Runtime"),
    ]
}

/// Web preview `DEPLOY` (Timeline).
pub fn deploy() -> Vec<TimelineItem> {
    use TimelineStatus::*;
    vec![
        TimelineItem::new("checkout", "Checkout").time("12:01:04").description("Cloned main at 9f3c2a1").status(Done),
        TimelineItem::new("build", "Build").time("12:01:19").description("Compiled 214 modules").status(Done),
        TimelineItem::new("test", "Test").time("12:02:41").description("1,284 tests passed").status(Done),
        TimelineItem::new("deploy", "Deploy").time("12:03:05").description("Rolling out to 3 of 8 regions").status(Active),
        TimelineItem::new("smoke", "Smoke test").description("Waiting for deploy").status(Pending),
    ]
}

/// Web preview `AGENT_RUN` (Timeline).
pub fn agent_run() -> Vec<TimelineItem> {
    use TimelineStatus::*;
    vec![
        TimelineItem::new("a", "Plan").time("09:12").description("Apollo outlined 4 steps").status(Done),
        TimelineItem::new("b", "Edit files").time("09:14").description("Changed 6 files in InvoiceService.kt").status(Done),
        TimelineItem::new("c", "Run tests").time("09:16").description("2 failures in RateTableTest").status(Error),
        TimelineItem::new("d", "Review").status(Pending),
    ]
}

/// Web preview `PROJECTS` (TrackList).
pub fn projects() -> Vec<TrackItem> {
    ["kotlin-service", "web-console", "billing-api", "data-pipeline", "design-system"]
        .into_iter()
        .zip(["~/work/kotlin-service", "~/work/web-console", "~/work/billing-api", "~/work/data/pipeline", "~/dev/design-system"])
        .map(|(id, path)| TrackItem::new(id, id).description(path))
        .collect()
}

const P: &str = "billing/src/main/kotlin";

/// Web preview `PROJECT` (Tree) and its `EXPANDED` ids.
pub fn project_tree() -> (Vec<TreeNode>, Vec<&'static str>) {
    let file = |name: &str, kind: FileKind| TreeNode::new(format!("{P}/{name}"), name.to_owned()).kind(kind);
    let nodes = vec![TreeNode::new("billing", "billing-service").kind(FileKind::Module).children([
        TreeNode::new("billing/src", "src").kind(FileKind::Folder).children([
            TreeNode::new("billing/src/main", "main").kind(FileKind::Folder).children([
                TreeNode::new(P, "kotlin").kind(FileKind::SourceFolder).children([
                    file("Application.kt", FileKind::Kotlin),
                    file("InvoiceService.kt", FileKind::Kotlin),
                    file("RateTable.kt", FileKind::Kotlin),
                ]),
                TreeNode::new("billing/src/main/resources", "resources").kind(FileKind::Resources).children([TreeNode::new(
                    "billing/src/main/resources/application.yaml",
                    "application.yaml",
                )
                .kind(FileKind::Yaml)]),
            ]),
            TreeNode::new("billing/src/test", "test")
                .kind(FileKind::TestFolder)
                .children([TreeNode::new("billing/src/test/InvoiceServiceTest.kt", "InvoiceServiceTest.kt").kind(FileKind::Kotlin)]),
        ]),
        TreeNode::new("billing/README.md", "README.md").kind(FileKind::Md),
    ])];
    (nodes, vec!["billing", "billing/src", "billing/src/main", P, "billing/src/main/resources"])
}

pub const PROJECT_SELECTED: &str = "billing/src/main/kotlin/InvoiceService.kt";

/// Web preview `VCS` (Tree).
pub fn vcs_tree() -> Vec<TreeNode> {
    let file = |name: &str, status: VcsStatus, meta: &str| {
        TreeNode::new(format!("app/src/{name}"), name.to_owned()).kind(FileKind::Kotlin).status(status).meta(meta.to_owned())
    };
    vec![TreeNode::new("app", "app").kind(FileKind::Module).children([
        TreeNode::new("app/src", "src").kind(FileKind::Folder).children([
            file("InvoiceService.kt", VcsStatus::Modified, "M"),
            file("RateTable.kt", VcsStatus::Added, "A"),
            file("LegacyClient.kt", VcsStatus::Deleted, "D"),
            file("Ledger.kt", VcsStatus::Conflict, "C"),
            TreeNode::new("app/src/Locked.kt", "Locked.kt").kind(FileKind::Kotlin).disabled(true),
        ]),
        TreeNode::new("app/dist", "dist").kind(FileKind::Folder).status(VcsStatus::Ignored),
        TreeNode::new("app/README.md", "README.md").kind(FileKind::Md),
    ])]
}

/// A generated tree of exactly `count` nodes (modules → folders → files), and the ids of its folders (to expand all).
pub fn big_tree(count: usize) -> (Vec<TreeNode>, Vec<SharedString>) {
    const KINDS: [FileKind; 6] = [FileKind::Kotlin, FileKind::Ts, FileKind::Rust, FileKind::Yaml, FileKind::Md, FileKind::Json];
    const EXT: [&str; 6] = ["kt", "ts", "rs", "yaml", "md", "json"];
    const STATUS: [VcsStatus; 8] = [
        VcsStatus::None, VcsStatus::None, VcsStatus::Modified, VcsStatus::None, VcsStatus::Added, VcsStatus::None,
        VcsStatus::None, VcsStatus::Ignored,
    ];
    let mut left = count;
    let mut expanded = Vec::new();
    let mut modules = Vec::new();
    let mut m = 0;
    while left > 0 {
        let module_id: SharedString = format!("mod-{m}").into();
        left -= 1;
        expanded.push(module_id.clone());
        let mut folders = Vec::new();
        let mut f = 0;
        while left > 0 && f < 6 {
            let folder_id: SharedString = format!("mod-{m}/dir-{f}").into();
            left -= 1;
            expanded.push(folder_id.clone());
            let files: Vec<TreeNode> = (0..left.min(14))
                .map(|i| {
                    let k = (m + f + i) % KINDS.len();
                    TreeNode::new(format!("{folder_id}/file-{i}.{}", EXT[k]), format!("File{m}{f}{i}.{}", EXT[k]))
                        .kind(KINDS[k])
                        .status(STATUS[(m * 3 + f + i) % STATUS.len()])
                })
                .collect();
            left -= files.len();
            folders.push(TreeNode::new(folder_id, format!("package{f}")).kind(FileKind::Folder).children(files));
            f += 1;
        }
        modules.push(TreeNode::new(module_id, format!("service-{m}")).kind(FileKind::Module).children(folders));
        m += 1;
    }
    (modules, expanded)
}
