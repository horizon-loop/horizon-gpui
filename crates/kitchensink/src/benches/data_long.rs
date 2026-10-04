//! Deterministic content for scene `long`: twelve titled blocks shaped like the GPUIX gallery's "AI agents" section
//! (`horizon-ui-gpuix/playground/sections/AiAgents.tsx`): rows of cards, lists inside cards, prose, tags and a runs
//! table. Static: nothing here animates, so the page draws no frames while idle.

use super::data::Rng;
use gpui::SharedString;

pub struct Block {
    pub title: &'static str,
    pub hint: &'static str,
    pub body: Body,
}

pub enum Body {
    /// Rows of `columns` equal-width cards.
    Grid { columns: usize, cards: Vec<GridCard> },
    /// Side-by-side cards each holding a list of rows (logs, checklists, sessions, diff lines).
    Lists(Vec<ListCard>),
    /// Paragraphs and a wrap of tags, next to a card of mono lines.
    Prose { paragraphs: Vec<SharedString>, tags: Vec<(&'static str, u8)>, code: ListCard },
    /// The dashboard's runs table.
    Table(Vec<Run>),
}

pub struct GridCard {
    pub title: SharedString,
    pub description: SharedString,
    pub paragraph: Option<SharedString>,
    /// (label, cat 1..=8)
    pub tags: Vec<(&'static str, u8)>,
    /// Footer metrics: (glyph, text).
    pub meta: Vec<(Glyph, SharedString)>,
    pub interactive: bool,
}

pub struct ListCard {
    pub title: SharedString,
    pub description: SharedString,
    pub mono: bool,
    pub rows: Vec<ListRow>,
}

pub struct ListRow {
    pub glyph: Glyph,
    pub text: SharedString,
    pub trailing: Option<SharedString>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Check,
    Circle,
    Alert,
    Sparkles,
    Branch,
    Clip,
    Calendar,
    List,
    Plus,
    Minus,
}

pub struct Run {
    pub name: SharedString,
    /// 0 running, 1 waiting, 2 failed, 3 passed.
    pub status: u8,
    pub duration: SharedString,
    pub owner: &'static str,
    pub cost: SharedString,
}

const TAGS: &[(&str, u8)] = &[
    ("planning", 1),
    ("tools", 2),
    ("review", 3),
    ("billing", 4),
    ("staging", 5),
    ("tests", 6),
    ("docs", 7),
    ("infra", 8),
    ("kotlin", 2),
    ("migration", 5),
];

const SENTENCES: &[&str] = &[
    "Apollo reads the failing test, reproduces it locally and narrows the flake to a shared clock.",
    "Every tool call is logged with its arguments, so a reviewer can replay the run step by step.",
    "Approvals wait for a human only when the action touches production data or spends money.",
    "The plan updates in place: finished steps collapse, the current one expands with its sub-steps.",
    "Context items pin to the tray; hovering one deepens its shadow without moving the layout.",
    "Suggestions stream in as ghost text and accept with Tab, one word at a time with Alt+Right.",
    "Token usage splits input, output and cached reads, and the meter warns at eighty percent.",
    "Each hunk can be accepted or rejected on its own; the split view keeps both sides aligned.",
    "Workflows are graphs of small agents; edges into a running node flow so progress is visible.",
    "Insights summarise the last day of runs: cost, failures, and the slowest tools by p90.",
    "A run that needs input pauses with a clear question instead of guessing and retrying.",
    "Sessions keep their scrollback, attachments and decisions, so resuming one is instant.",
];

const NAMES: &[&str] = &["Apollo", "Hermes", "Athena", "Iris", "Atlas", "Nike", "Helios", "Selene"];
const OWNERS: &[&str] = &["Andrei Popescu", "Mara Ionescu", "Luca Stan", "Ioana Dima", "Victor Rusu"];

fn sentence(rng: &mut Rng) -> &'static str {
    SENTENCES[rng.below(SENTENCES.len())]
}

fn paragraph(rng: &mut Rng, sentences: usize) -> SharedString {
    (0..sentences).map(|_| sentence(rng)).collect::<Vec<_>>().join(" ").into()
}

fn tags(rng: &mut Rng, max: usize) -> Vec<(&'static str, u8)> {
    let mut out: Vec<(&'static str, u8)> = Vec::new();
    let n = rng.below(max + 1);
    while out.len() < n {
        let tag = TAGS[rng.below(TAGS.len())];
        if !out.iter().any(|t| t.0 == tag.0) {
            out.push(tag);
        }
    }
    out
}

fn glyph(rng: &mut Rng) -> Glyph {
    [Glyph::Check, Glyph::Check, Glyph::Circle, Glyph::Alert, Glyph::Sparkles, Glyph::Branch][rng.below(6)]
}

fn grid_card(rng: &mut Rng, title: String, description: &str, prose: bool, interactive: bool) -> GridCard {
    GridCard {
        title: title.into(),
        description: description.to_string().into(),
        paragraph: prose.then(|| {
            let sentences = 1 + rng.below(2);
            paragraph(rng, sentences)
        }),
        tags: tags(rng, 3),
        meta: vec![
            (Glyph::List, format!("{}/{}", rng.below(6), 6).into()),
            (Glyph::Clip, (1 + rng.below(4)).to_string().into()),
            (Glyph::Calendar, format!("{}m {:02}s", rng.below(9), rng.below(60)).into()),
        ],
        interactive,
    }
}

fn list_card(rng: &mut Rng, title: &str, description: &str, rows: usize, mono: bool) -> ListCard {
    ListCard {
        title: title.to_string().into(),
        description: description.to_string().into(),
        mono,
        rows: (0..rows)
            .map(|i| {
                if mono {
                    let (glyph, line) = match rng.below(4) {
                        0 => (Glyph::Plus, "+    val window = clock.now() - started"),
                        1 => (Glyph::Minus, "-    val window = System.currentTimeMillis() - started"),
                        2 => (Glyph::Circle, "     if (window > timeout) return Result.Timeout"),
                        _ => (Glyph::Circle, "     invoices.forEach { settle(it, clock) }"),
                    };
                    ListRow { glyph, text: line.into(), trailing: Some(format!("{}", 40 + i).into()) }
                } else {
                    let text = sentence(rng);
                    let text = text.split(',').next().unwrap_or(text).trim_end_matches('.');
                    ListRow {
                        glyph: glyph(rng),
                        text: text.to_string().into(),
                        trailing: rng.chance(60).then(|| format!("{}.{}s", rng.below(20), rng.below(10)).into()),
                    }
                }
            })
            .collect(),
    }
}

/// The page: twelve blocks, about 6,000 px tall at the default 1200 px window width.
pub fn page() -> Vec<Block> {
    let mut rng = Rng::new(0x0_A6E_7_5EC);
    let rng = &mut rng;
    let states = ["Acting", "Thinking", "Waiting", "Done", "Failed", "Idle"];
    vec![
        Block {
            title: "AgentStatus",
            hint: "Avatar ring and label shimmer only while thinking / acting",
            body: Body::Grid {
                columns: 3,
                cards: (0..9)
                    .map(|i| {
                        let name = NAMES[i % NAMES.len()];
                        let state = states[i % states.len()];
                        grid_card(rng, format!("{name} · {state}"), "Editing InvoiceService.kt", false, true)
                    })
                    .collect(),
            },
        },
        Block {
            title: "AgentLiveView",
            hint: "Live screen, growing action log, Pause / Take over / Stop",
            body: Body::Lists(vec![
                list_card(rng, "Action log", "apollo-deep · 14 steps", 12, false),
                list_card(rng, "Screen", "staging.example.dev/invoices", 8, false),
            ]),
        },
        Block {
            title: "PlanChecklist",
            hint: "Nested sub-steps; click a row to cycle its status",
            body: Body::Lists(vec![
                list_card(rng, "Plan", "Fix the flaky settlement test", 9, false),
                list_card(rng, "Plan", "Capsules variant", 9, false),
            ]),
        },
        Block {
            title: "PermissionPrompt",
            hint: "Esc deny (opens note) · ⏎ allow once · ⌘⏎ always",
            body: Body::Grid {
                columns: 2,
                cards: (0..4)
                    .map(|i| {
                        let name = NAMES[(i + 2) % NAMES.len()];
                        grid_card(rng, format!("{name} wants to run a command"), "Shell · staging", true, false)
                    })
                    .collect(),
            },
        },
        Block {
            title: "SessionList · TokenUsage · ContextMeter",
            hint: "Roving rows with a gliding highlight; hover the compact meter",
            body: Body::Lists(vec![
                list_card(rng, "Sessions", "Today", 10, false),
                list_card(rng, "Token usage", "$18.42 today", 6, false),
                list_card(rng, "Context", "142k of 200k tokens", 6, false),
            ]),
        },
        Block {
            title: "ContextTray",
            hint: "Hover deepens the shadow (no lift); pin and remove on hover or focus",
            body: Body::Grid {
                columns: 4,
                cards: (0..8)
                    .map(|i| grid_card(rng, format!("context-{}.kt", i + 1), "Pinned file", false, true))
                    .collect(),
            },
        },
        Block {
            title: "DiffReview",
            hint: "Hover a hunk for Accept / Reject; Unified or Split",
            body: Body::Lists(vec![
                list_card(rng, "InvoiceService.kt", "Unified · 2 hunks", 14, true),
                list_card(rng, "SettlementTest.kt", "Split · 1 hunk", 14, true),
            ]),
        },
        Block {
            title: "InlineSuggestion · SelectionToolbar",
            hint: "Focus the code: Tab accept, Esc dismiss, ⌥↓ next",
            body: Body::Prose {
                paragraphs: (0..6).map(|_| paragraph(rng, 3)).collect(),
                tags: TAGS.to_vec(),
                code: list_card(rng, "Suggestion", "3 alternatives", 10, true),
            },
        },
        Block {
            title: "DecisionCard · ParameterPanel",
            hint: "Arrow keys move the choice; checked option deepens, nothing lifts",
            body: Body::Lists(vec![
                list_card(rng, "How should I fix the flaky test?", "Pick one", 6, false),
                list_card(rng, "Generation", "Parameters", 8, false),
            ]),
        },
        Block {
            title: "WorkflowGraph",
            hint: "Edges into a running node flow; arrow keys walk the graph",
            body: Body::Grid {
                columns: 5,
                cards: (0..10)
                    .map(|i| grid_card(rng, format!("Step {}", i + 1), NAMES[i % NAMES.len()], false, true))
                    .collect(),
            },
        },
        Block {
            title: "InsightCarousel",
            hint: "Three cards a page",
            body: Body::Grid {
                columns: 3,
                cards: ["Cost per run", "Failure rate", "Slowest tool", "Approvals", "Cache hits", "Retries"]
                    .into_iter()
                    .map(|title| grid_card(rng, title.to_string(), "Last 24 hours", true, true))
                    .collect(),
            },
        },
        Block {
            title: "Agent dashboard",
            hint: "DataGrid is not ported, so runs are a plain table",
            body: Body::Table(
                (0..24)
                    .map(|i| {
                        let seconds = 20 + rng.below(900);
                        Run {
                            name: format!("{} · nightly triage #{}", NAMES[i % NAMES.len()], 400 + i).into(),
                            status: rng.below(4) as u8,
                            duration: format!("{}m {:02}s", seconds / 60, seconds % 60).into(),
                            owner: OWNERS[rng.below(OWNERS.len())],
                            cost: format!("${}.{:02}", rng.below(4), rng.below(100)).into(),
                        }
                    })
                    .collect(),
            ),
        },
    ]
}
