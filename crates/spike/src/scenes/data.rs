//! Deterministic scene data: the board's 200 tasks and labels, and the scene variant switches. Same seed, same
//! board, every run and machine, so `measure` numbers and `shot` PNGs are comparable.

use gpui::SharedString;
use std::sync::LazyLock;

/// Which kit builds the cards of `board` and `long` (`SPIKE_CARDS`), so `measure` can show what the component layer
/// costs on the same layout: `horizon` (default) uses `horizon`'s Card, Tag and Icon; `plain` hand-rolls them from
/// divs (one quad + shadows per card, no Surface layers, no focus handle, div glyphs).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kit {
    Horizon,
    Plain,
}

pub static KIT: LazyLock<Kit> = LazyLock::new(|| match std::env::var("SPIKE_CARDS").as_deref() {
    Ok("plain") => Kit::Plain,
    Ok("horizon") | Err(_) => Kit::Horizon,
    Ok(other) => panic!("SPIKE_CARDS: unknown kit `{other}` (horizon, plain)"),
});

/// Tiny xorshift64*: deterministic, no dependency.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }

    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `0..n`.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    /// True with probability `percent` / 100.
    pub fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

/// Board column kind; picks the status glyph (reference `StatusIcon` categories).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Backlog,
    Unstarted,
    Started,
    Review,
}

pub struct Status {
    pub name: &'static str,
    pub kind: StatusKind,
    /// Categorical colour index 1..=8 (`cat-N`).
    pub cat: u8,
    pub tasks: Vec<Task>,
}

/// Linear-style priority, as in most trackers: 0 none, 1 urgent, 2 high, 3 medium, 4 low.
pub type Priority = u8;

pub struct Label {
    pub name: &'static str,
    /// Categorical colour index 1..=8 (`cat-N`).
    pub cat: u8,
}

pub const LABELS: &[Label] = &[
    Label { name: "desktop", cat: 1 },
    Label { name: "core", cat: 3 },
    Label { name: "web", cat: 2 },
    Label { name: "git", cat: 5 },
    Label { name: "agents", cat: 6 },
    Label { name: "design", cat: 4 },
    Label { name: "perf", cat: 7 },
    Label { name: "infra", cat: 8 },
];

#[derive(Clone)]
pub struct Task {
    /// Stable domain id, used for element ids.
    pub id: u32,
    /// `OLY-142`.
    pub reference: SharedString,
    pub priority: Priority,
    pub title: SharedString,
    /// Indexes into [`LABELS`], 0..=3 of them.
    pub labels: Vec<usize>,
    /// (done, total)
    pub subtasks: Option<(u8, u8)>,
    pub checklist: Option<(u8, u8)>,
    pub attachments: u8,
    /// `Oct 9`.
    pub due: Option<SharedString>,
}

impl Task {
    pub fn has_foot(&self) -> bool {
        !self.labels.is_empty()
            || self.subtasks.is_some()
            || self.checklist.is_some()
            || self.attachments > 0
            || self.due.is_some()
    }
}

const TITLES: &[&str] = &[
    "Web app on Bun.serve + horizon-ui",
    "Git info per project: branch, dirty state, last commit",
    "tasks CLI + MCP so agents can create and move tasks",
    "Board drag and drop between columns",
    "Attachments: copy in, reveal in Finder, delete",
    "Project settings: statuses and labels editor",
    "Onboarding and workspace switcher",
    "Task sheet with checklist and subtasks",
    "Core: SQLite stores and migrations",
    "Keyboard navigation across the board, with roving focus that survives column moves and filtering",
    "Filter bar: text, labels, priority",
    "Archive done tasks after 14 days",
    "Sync status indicator in the sidebar footer",
    "Command palette with recent tasks and fuzzy matching on references",
    "Import from Linear export (CSV)",
    "Due date picker",
    "Collapse Done and Canceled into strips",
    "Undo for move, archive and delete",
    "Native menu bar: File, Edit, View, Window",
    "Watch the project folder and reload tasks changed on disk by another process or an agent",
    "Markdown in task descriptions",
    "Empty states for board and list",
    "Window state restore (size, position, last project)",
    "Agent run log attached to a task, streamed live while the run is in progress",
    "Bulk select and move",
    "Labels: colour picker with the eight categorical hues",
    "Crash reporting opt-in",
    "Search across all projects",
    "Subtask progress ring on the card",
    "Release pipeline: notarize, staple, upload, update the appcast and announce",
];

const MONTHS: &[&str] = &["Sep", "Oct", "Nov"];

/// The board: Backlog 90, Todo 60, In Progress 35, In Review 15 = 200 tasks, so columns scroll independently.
pub fn board() -> Vec<Status> {
    let mut rng = Rng::new(0x0_1A_B0_A2D);
    let mut next_id = 1u32;
    let columns = [
        ("Backlog", StatusKind::Backlog, 8u8, 90usize),
        ("Todo", StatusKind::Unstarted, 1, 60),
        ("In Progress", StatusKind::Started, 4, 35),
        ("In Review", StatusKind::Review, 6, 15),
    ];
    columns
        .into_iter()
        .map(|(name, kind, cat, count)| Status {
            name,
            kind,
            cat,
            tasks: (0..count)
                .map(|_| {
                    let id = next_id;
                    next_id += 1;
                    task(id, &mut rng)
                })
                .collect(),
        })
        .collect()
}

fn task(id: u32, rng: &mut Rng) -> Task {
    let label_count = [0, 1, 1, 1, 2, 2, 3][rng.below(7)];
    let mut labels = Vec::with_capacity(label_count);
    while labels.len() < label_count {
        let label = rng.below(LABELS.len());
        if !labels.contains(&label) {
            labels.push(label);
        }
    }
    let total = |rng: &mut Rng| 2 + rng.below(7) as u8;
    let subtasks = rng.chance(25).then(|| {
        let n = total(rng);
        (rng.below(n as usize + 1) as u8, n)
    });
    let checklist = rng.chance(40).then(|| {
        let n = total(rng);
        (rng.below(n as usize + 1) as u8, n)
    });
    let attachments = if rng.chance(30) { 1 + rng.below(4) as u8 } else { 0 };
    let due = rng.chance(30).then(|| format!("{} {}", MONTHS[rng.below(MONTHS.len())], 1 + rng.below(28)).into());
    Task {
        id,
        reference: format!("OLY-{}", 100 + id).into(),
        priority: [0, 1, 2, 2, 3, 3, 3, 4, 4][rng.below(9)],
        title: TITLES[rng.below(TITLES.len())].into(),
        labels,
        subtasks,
        checklist,
        attachments,
        due,
    }
}
