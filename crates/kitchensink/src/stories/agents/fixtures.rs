//! The web `ai/fixtures.ts` demo data the agents stories and gallery share, plus the large perf fixtures (a 2,000-line
//! diff, 300 sessions, a wide workflow).

#![allow(dead_code)]

use gpui::SharedString;
use horizon_agents::prelude::*;
use horizon_agents::LogEntry;
use horizon_chat::{AgentState, PlanItem, PlanStatus, ResultKind, SessionItem, ToolRunData, ToolRunStatus};
use horizon_core::Tone;

pub const DEMO_EDIT_DIFF: &str = "@@ InvoiceService.kt\n-    val rate = rates[invoice.currency] ?: defaultRate\n+    val rate = rateTable.lookup(invoice.currency)\n+        ?: throw MissingRateException(invoice.currency)";

/// Three finished tool calls from the InvoiceService to RateTable refactor.
pub fn demo_tool_calls() -> Vec<ToolRunData> {
    vec![
        ToolRunData::new("t1", "read_file", ToolRunStatus::Success)
            .title("Read InvoiceService.kt")
            .duration_ms(120)
            .arg("path", "billing/InvoiceService.kt")
            .arg("lines", "1-214")
            .result(
                "class InvoiceService(\n    private val ledger: Ledger,\n    private val rateTable: RateTable,\n) {\n    fun post(invoice: Invoice): Receipt {",
                ResultKind::Code,
            ),
        ToolRunData::new("t2", "edit_file", ToolRunStatus::Success)
            .title("Edit InvoiceService.kt")
            .duration_ms(340)
            .arg("path", "billing/InvoiceService.kt")
            .arg("replacements", "1")
            .result(DEMO_EDIT_DIFF, ResultKind::Diff),
        ToolRunData::new("t3", "bash", ToolRunStatus::Success)
            .title("./build test --only InvoiceServiceTest")
            .duration_ms(4200)
            .arg("command", "./build test --only InvoiceServiceTest")
            .arg("cwd", "billing/")
            .result(
                "InvoiceServiceTest\n  posts a ledger entry ........ ok\n  missing rate throws ......... ok\n2 passed, 0 failed",
                ResultKind::Text,
            ),
    ]
}

/// A five step plan: two done, one active, two pending.
pub fn demo_plan() -> Vec<PlanItem> {
    vec![
        PlanItem::new("p1", "Read InvoiceService and its call sites", PlanStatus::Done),
        PlanItem::new("p2", "Replace the inline rate map with RateTable.lookup", PlanStatus::Done)
            .detail("billing/InvoiceService.kt"),
        PlanItem::new("p3", "Throw MissingRateException when a rate is absent", PlanStatus::Active).detail("Editing post()"),
        PlanItem::new("p4", "Add a test for the missing-rate path", PlanStatus::Pending),
        PlanItem::new("p5", "Run InvoiceServiceTest", PlanStatus::Pending),
    ]
}

/// The PlanChecklist stories' every-status plan.
pub fn plan_states() -> Vec<PlanItem> {
    vec![
        PlanItem::new("a", "Read InvoiceService.kt", PlanStatus::Done),
        PlanItem::new("b", "Drop the defaultRate fallback", PlanStatus::Skipped).detail("Still used by the export job"),
        PlanItem::new("c", "Update the call sites", PlanStatus::Active).children([
            PlanItem::new("c1", "billing/InvoiceService.kt", PlanStatus::Done),
            PlanItem::new("c2", "billing/LedgerExport.kt", PlanStatus::Active),
        ]),
        PlanItem::new("d", "Run InvoiceServiceTest", PlanStatus::Failed).detail("1 failing"),
        PlanItem::new("e", "Summarise the change", PlanStatus::Pending),
    ]
}

/// The SessionList stories' five sessions.
pub fn sessions() -> Vec<SessionItem> {
    vec![
        SessionItem::new("s1", "Move InvoiceService onto RateTable", AgentState::Acting, "now")
            .branch("rate-table-refactor")
            .changes(42, 31),
        SessionItem::new("s2", "Approve the ledger export change", AgentState::Waiting, "2m")
            .branch("ledger-export")
            .changes(8, 2)
            .unread(true),
        SessionItem::new("s3", "Fix flaky currency rounding test", AgentState::Error, "14m")
            .branch("fix-rounding-test")
            .changes(3, 3),
        SessionItem::new("s4", "Document the RateTable cache", AgentState::Done, "1h").branch("docs-rate-table").changes(64, 0),
        SessionItem::new("s5", "Rename MissingRateException", AgentState::Done, "3h").changes(12, 12),
    ]
}

pub fn sparse_sessions() -> Vec<SessionItem> {
    vec![
        SessionItem::new("a", "Explain the billing module", AgentState::Idle, "now"),
        SessionItem::new("b", "Rename MissingRateException", AgentState::Thinking, "1m").unread(true),
    ]
}

/// `count` sessions cycling through every state, branch and change shape (perf: SessionList with 300 sessions).
pub fn many_sessions(count: usize) -> Vec<SessionItem> {
    const TITLES: [&str; 8] = [
        "Move InvoiceService onto RateTable",
        "Approve the ledger export change",
        "Fix flaky currency rounding test",
        "Document the RateTable cache",
        "Rename MissingRateException",
        "Trim the billing module imports",
        "Explain the billing module",
        "Batch ledger reversals per account",
    ];
    const STATES: [AgentState; 6] =
        [AgentState::Acting, AgentState::Waiting, AgentState::Error, AgentState::Done, AgentState::Thinking, AgentState::Idle];
    const UPDATED: [&str; 6] = ["now", "2m", "14m", "1h", "3h", "Yesterday"];
    (0..count)
        .map(|i| {
            let mut s = SessionItem::new(
                SharedString::from(format!("s{i}")),
                SharedString::from(format!("{} #{}", TITLES[i % TITLES.len()], i + 1)),
                STATES[i % STATES.len()],
                UPDATED[i % UPDATED.len()],
            );
            if i % 5 != 4 {
                s = s.branch(SharedString::from(format!("branch-{}", i + 1)));
            }
            if i % 7 != 6 {
                s = s.changes((i * 13 % 97) as u32, (i * 7 % 41) as u32);
            }
            s.unread(i % 9 == 1)
        })
        .collect()
}

pub fn demo_live_log() -> Vec<LogEntry> {
    vec![
        LogEntry::new("10:42:07", "Opened Billing, then Plans"),
        LogEntry::new("10:42:11", "Read the current plan table"),
        LogEntry::new("10:42:19", "Selected the Pro plan row"),
        LogEntry::new("10:42:26", "Changed the seat limit to 25"),
        LogEntry::new("10:42:31", "Saving the draft"),
    ]
}

pub fn wait_log() -> Vec<LogEntry> {
    vec![
        LogEntry::new("10:42:07", "Opened Billing, then Plans"),
        LogEntry::new("10:42:11", "Read the current plan table"),
        LogEntry::new("10:42:19", "Selected the Pro plan row"),
        LogEntry::new("10:42:26", "Changed the price to $24 per seat"),
        LogEntry::new("10:42:31", "Waiting for approval to publish"),
    ]
}

pub fn done_log() -> Vec<LogEntry> {
    vec![
        LogEntry::new("10:42:07", "Opened Billing, then Plans"),
        LogEntry::new("10:42:19", "Selected the Pro plan row"),
        LogEntry::new("10:42:26", "Changed the seat limit to 25"),
        LogEntry::new("10:42:31", "Saved the draft"),
        LogEntry::new("10:42:40", "Published the plan change"),
    ]
}

pub fn demo_decisions() -> Vec<DecisionOption> {
    vec![
        DecisionOption::new(
            "fake-clock",
            "Inject a fake clock",
            "The test waits on the real clock for the retry window. A fake clock removes the race.",
        )
        .recommended(true)
        .effort(Effort::Medium)
        .pros(["Fixes the cause, not the symptom", "Test runs in milliseconds"])
        .cons(["Touches InvoiceService's constructor"]),
        DecisionOption::new("retry", "Retry up to 3 times", "Wrap the test in a retry rule so one slow run no longer fails the build.")
            .effort(Effort::Low)
            .pros(["One-line change"])
            .cons(["Hides the race", "Triples worst-case runtime"]),
        DecisionOption::new("integration", "Rewrite as an integration test", "Run the scenario against a real database and message queue.")
            .effort(Effort::High)
            .pros(["Covers the whole posting path"])
            .cons(["Needs a test container", "Slower CI"]),
    ]
}

pub fn rounding_decisions() -> Vec<DecisionOption> {
    vec![
        DecisionOption::new(
            "bigdecimal",
            "Switch to BigDecimal",
            "Store amounts as BigDecimal with HALF_EVEN rounding at the ledger boundary.",
        )
        .recommended(true)
        .effort(Effort::High)
        .pros(["Exact for every currency", "Matches the finance export"])
        .cons(["Touches 14 call sites"]),
        DecisionOption::new("cents", "Keep cents as Long", "Convert to minor units once in RateTable and keep integer maths everywhere else.")
            .effort(Effort::Medium)
            .pros(["Fast and simple"])
            .cons(["Breaks for 3-decimal currencies"]),
        DecisionOption::new("round", "Round on display only", "Leave the stored values alone and round in the invoice template.")
            .effort(Effort::Low)
            .pros(["No schema change"])
            .cons(["Ledger totals still drift"]),
    ]
}

pub fn demo_insights() -> Vec<Insight> {
    vec![
        Insight::new("flaky", "Test flakiness").value("2.1%").delta(-18.4).tone(Tone::Success)
            .series([4.2, 4.0, 3.8, 3.9, 3.4, 3.1, 2.9, 2.6, 2.4, 2.2, 2.1]).body("Down since the fake clock landed in billing."),
        Insight::new("build", "Build time").value("6m 12s").delta(4.3).tone(Tone::Warning)
            .series([5.4, 5.5, 5.5, 5.7, 5.6, 5.9, 6.0, 5.9, 6.1, 6.2]).body("Cache misses on the shared module."),
        Insight::new("success", "Agent success rate").value("87%").delta(5.2).tone(Tone::Success)
            .series([78., 80., 79., 82., 83., 85., 84., 86., 87.]).body("Tasks merged without human edits."),
        Insight::new("review", "Review turnaround").value("3h 40m").delta(-9.1).tone(Tone::Success)
            .series([6.1, 5.8, 5.2, 4.9, 4.6, 4.1, 3.9, 3.7]).body("Median time to first review."),
        Insight::new("tokens", "Token spend").value("1.42M").delta(12.6).tone(Tone::Warning)
            .series([820., 940., 760., 1100., 1240., 980., 1180., 1320., 1420.]).body("Mostly long-context refactors."),
        Insight::new("incidents", "Open incidents").value("2").delta(0.).tone(Tone::Neutral)
            .series([3., 3., 2., 4., 3., 2., 2., 2.]).body("Both are in the billing export."),
    ]
}

pub fn billing_insights() -> Vec<Insight> {
    vec![
        Insight::new("p95", "Invoice API p95").value("182 ms").delta(-11.2).tone(Tone::Success)
            .series([240., 232., 228., 215., 210., 204., 196., 190., 182.]).body("RateTable cache hit rate is now 94%."),
        Insight::new("errors", "Missing-rate errors").value("37").delta(8.4).tone(Tone::Warning)
            .series([22., 25., 24., 28., 31., 30., 34., 37.]).body("All from the new BRL feed."),
        Insight::new("coverage", "Billing test coverage").value("81%").delta(3.1).tone(Tone::Success)
            .series([74., 75., 75., 77., 78., 79., 80., 81.]).body("Missing-rate and refund paths covered."),
        Insight::new("refunds", "Refund latency").value("1.4 s").delta(-22.0).tone(Tone::Success)
            .series([2.1, 2.0, 1.9, 1.8, 1.7, 1.6, 1.5, 1.4]).body("Ledger reversals now batch per account."),
        Insight::new("drift", "Ledger drift").value("$0.00").delta(0.).tone(Tone::Neutral)
            .series([4., 2., 1., 0., 0., 0., 0., 0.]).body("No drift since the fail-fast change."),
        Insight::new("runs", "Apollo runs this week").value("64").delta(0.).tone(Tone::Neutral)
            .series([9., 8., 10., 9., 9., 10., 9.]).body("Steady since the RateTable refactor."),
    ]
}

/// JS `toLocaleString("en-US")` for integers.
pub fn thousands(v: f32) -> SharedString {
    let n = v.round() as i64;
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}").into() } else { out.into() }
}

pub fn demo_param_fields() -> Vec<ParameterField> {
    vec![
        ParameterField::new("temperature", "Temperature", 0., 2., 0.05, 0.7)
            .format(|v| format!("{v:.2}").into())
            .hint("Higher values vary the wording more."),
        ParameterField::new("top-p", "Top-p", 0., 1., 0.01, 0.95).format(|v| format!("{v:.2}").into()),
        ParameterField::new("max-tokens", "Max tokens", 256., 32768., 256., 4096.).format(thousands).hint("Upper bound for one reply."),
    ]
}

pub fn demo_param_options() -> Vec<ParameterOption> {
    vec![ParameterOption::new("thinking", "Extended thinking", true), ParameterOption::new("stream", "Stream responses", true)]
}

pub fn review_fields() -> Vec<ParameterField> {
    vec![
        ParameterField::new("temperature", "Temperature", 0., 2., 0.05, 0.2)
            .format(|v| format!("{v:.2}").into())
            .hint("Keep low for review comments."),
        ParameterField::new("max-files", "Files per pass", 1., 40., 1., 12.).format(|v| format!("{} files", v.round()).into()),
        ParameterField::new("budget", "Context budget", 8000., 200000., 1000., 64000.)
            .format(|v| format!("{}K tokens", (v / 1000.).round()).into())
            .hint("Apollo trims older context past this point."),
    ]
}

pub fn review_options() -> Vec<ParameterOption> {
    vec![
        ParameterOption::new("tests", "Run tests before commenting", true),
        ParameterOption::new("nits", "Include style nits", false),
    ]
}

/// The PermissionPrompt default action.
pub fn default_action() -> PermissionAction {
    PermissionAction::new("bash", "Run the InvoiceService tests")
        .command("./build test --only InvoiceServiceTest")
        .files(["billing/InvoiceServiceTest.kt"])
        .risk(Risk::Medium)
}

pub const DEFAULT_PERMISSION_DESCRIPTION: &str =
    "The run checks the InvoiceService change. Nothing is written outside the workspace.";

fn kt(text: &str) -> DiffLine {
    DiffLine::context(text.to_string())
}
fn add(text: &str) -> DiffLine {
    DiffLine::added(text.to_string())
}
fn del(text: &str) -> DiffLine {
    DiffLine::removed(text.to_string())
}

/// The DiffReview stories' reviewed file (accepted, rejected, pending hunks).
pub fn reviewed_diff() -> Vec<DiffFile> {
    vec![DiffFile::new("billing/InvoiceService.kt", [
        DiffHunk::new("a", "@@ -41,3 +41,4 @@ fun post", [
            kt("    fun post(invoice: Invoice): Receipt {"),
            del("        val rate = rates[invoice.currency] ?: defaultRate"),
            add("        val rate = rateTable.lookup(invoice.currency)"),
            add("            ?: throw MissingRateException(invoice.currency)"),
        ])
        .status(HunkStatus::Accepted),
        DiffHunk::new("b", "@@ -58,2 +59,3 @@ fun refund", [
            kt("    fun refund(receipt: Receipt): Receipt {"),
            del("        return ledger.reverse(receipt.id)"),
            add("        return ledger.reverse(receipt)"),
        ])
        .status(HunkStatus::Rejected),
        DiffHunk::new("c", "@@ -70,2 +72,3 @@ fun export", [
            kt("        val rows = ledger.rows()"),
            add("        log.info(\"exporting \" + rows.size + \" rows\")"),
            kt("        return rows"),
        ]),
    ])
    .kind(horizon_core::components::FileKind::Kotlin)
    .counts(4, 2)]
}

/// The DiffReview stories' two pending files.
pub fn pending_diff() -> Vec<DiffFile> {
    vec![
        DiffFile::new("billing/InvoiceService.kt", [DiffHunk::new("h1", "@@ -41,5 +41,6 @@ fun post", [
            kt("    fun post(invoice: Invoice): Receipt {"),
            del("        val rate = rates[invoice.currency] ?: defaultRate"),
            add("        val rate = rateTable.lookup(invoice.currency)"),
            add("            ?: throw MissingRateException(invoice.currency)"),
            kt("        val amount = invoice.total.convert(rate)"),
            del("        return Receipt(invoice.id, amount)"),
            add("        return Receipt(invoice.id, ledger.record(invoice, amount).amount)"),
            kt("    }"),
        ])])
        .kind(horizon_core::components::FileKind::Kotlin)
        .counts(3, 2),
        DiffFile::new("billing/RateTable.kt", [DiffHunk::new("h2", "@@ -6,3 +6,5 @@ fun lookup", [
            kt("    fun lookup(currency: Currency): Rate? {"),
            del("        return cache[currency]"),
            add("        cache[currency]?.let { return it }"),
            add("        val rate = source.fetch(currency) ?: return null"),
            add("        return rate.also { cache[currency] = it }"),
            kt("    }"),
        ])])
        .kind(horizon_core::components::FileKind::Kotlin)
        .counts(3, 1),
    ]
}

/// A large review (perf): `files` Kotlin files of `hunks` hunks of ~`lines` lines each.
pub fn big_diff(target_lines: usize) -> Vec<DiffFile> {
    const BODY: [&str; 10] = [
        "    fun post(invoice: Invoice): Receipt {",
        "        val rate = rateTable.lookup(invoice.currency)",
        "            ?: throw MissingRateException(invoice.currency)",
        "        val amount = invoice.total.convert(rate)",
        "        val entry = ledger.record(invoice, amount)",
        "        log.info(\"posted \" + invoice.id + \" at \" + rate.value)",
        "        return Receipt(invoice.id, entry.amount)",
        "    }",
        "",
        "    /** Drops every cached rate, used when the feed reconnects. */",
    ];
    let mut files = Vec::new();
    let mut total = 0;
    let mut f = 0;
    while total < target_lines {
        let mut hunks = Vec::new();
        for h in 0..8 {
            let start = 10 + h * 40;
            let lines: Vec<DiffLine> = (0..25)
                .map(|i| {
                    let text = BODY[(i + h + f) % BODY.len()];
                    match (i + f) % 6 {
                        1 => del(text),
                        2 | 3 => add(text),
                        _ => kt(text),
                    }
                })
                .collect();
            total += lines.len();
            hunks.push(DiffHunk::new(
                SharedString::from(format!("f{f}h{h}")),
                SharedString::from(format!("@@ -{start},20 +{start},22 @@ fun post")),
                lines,
            ));
        }
        files.push(DiffFile::new(SharedString::from(format!("billing/module{f}/InvoiceService{f}.kt")), hunks));
        f += 1;
    }
    files
}

pub fn demo_flow() -> (Vec<FlowNode>, Vec<FlowEdge>) {
    (
        vec![
            FlowNode::new("pr", "PR opened", NodeKind::Trigger).status(NodeStatus::Done).detail("billing/rate-table"),
            FlowNode::new("review", "Review agent", NodeKind::Agent).status(NodeStatus::Running).detail("Reading 6 files"),
            FlowNode::new("tests", "Tests pass?", NodeKind::Condition).detail("Billing tests"),
            FlowNode::new("merge", "Merge", NodeKind::Output).detail("Squash into main"),
            FlowNode::new("changes", "Request changes", NodeKind::Output).detail("Comment on PR"),
        ],
        vec![
            FlowEdge::new("pr", "review"),
            FlowEdge::new("review", "tests"),
            FlowEdge::new("tests", "merge").label("yes"),
            FlowEdge::new("tests", "changes").label("no"),
        ],
    )
}

pub fn kind_flow() -> (Vec<FlowNode>, Vec<FlowEdge>) {
    (
        vec![
            FlowNode::new("t", "Nightly schedule", NodeKind::Trigger).status(NodeStatus::Done).detail("02:00 UTC"),
            FlowNode::new("a", "Triage agent", NodeKind::Agent).status(NodeStatus::Done).detail("Grouped 14 failures"),
            FlowNode::new("x", "Run test suite", NodeKind::Tool).status(NodeStatus::Running).detail("./build test"),
            FlowNode::new("c", "Any failures?", NodeKind::Condition),
            FlowNode::new("e", "Open issue", NodeKind::Output).status(NodeStatus::Error).detail("Tracker unreachable"),
            FlowNode::new("o", "Post summary", NodeKind::Output),
        ],
        vec![
            FlowEdge::new("t", "a"),
            FlowEdge::new("a", "x"),
            FlowEdge::new("x", "c"),
            FlowEdge::new("c", "e").label("yes"),
            FlowEdge::new("c", "o").label("no"),
        ],
    )
}

pub fn long_flow() -> (Vec<FlowNode>, Vec<FlowEdge>) {
    (
        vec![
            FlowNode::new("a", "Fetch changes", NodeKind::Tool).status(NodeStatus::Done),
            FlowNode::new("b", "Review agent", NodeKind::Agent).status(NodeStatus::Done),
            FlowNode::new("c", "Apply fixes", NodeKind::Agent).status(NodeStatus::Running).detail("2 of 5 files"),
            FlowNode::new("d", "Publish", NodeKind::Output),
        ],
        vec![
            FlowEdge::new("a", "b"),
            FlowEdge::new("b", "c"),
            FlowEdge::new("c", "d"),
            FlowEdge::new("a", "d").label("no changes"),
        ],
    )
}

pub fn horizontal_flow() -> (Vec<FlowNode>, Vec<FlowEdge>) {
    (
        vec![
            FlowNode::new("pr", "PR opened", NodeKind::Trigger).status(NodeStatus::Done).detail("billing/rate-table"),
            FlowNode::new("review", "Review agent", NodeKind::Agent).status(NodeStatus::Running).detail("Reading 6 files"),
            FlowNode::new("approve", "Approve", NodeKind::Output).detail("Squash into main"),
            FlowNode::new("changes", "Request changes", NodeKind::Output).detail("Comment on PR"),
        ],
        vec![
            FlowEdge::new("pr", "review"),
            FlowEdge::new("review", "approve").label("clean"),
            FlowEdge::new("review", "changes").label("issues"),
        ],
    )
}

/// A wide pipeline (perf): `stages` ranks of `width` parallel steps, fully connected rank to rank, with skip edges.
pub fn big_flow(stages: usize, width: usize) -> (Vec<FlowNode>, Vec<FlowEdge>) {
    let kinds = [NodeKind::Tool, NodeKind::Agent, NodeKind::Condition, NodeKind::Output];
    let statuses = [NodeStatus::Done, NodeStatus::Running, NodeStatus::Idle, NodeStatus::Error];
    let mut nodes = vec![FlowNode::new("start", "Nightly schedule", NodeKind::Trigger).status(NodeStatus::Done)];
    let mut edges = Vec::new();
    let mut prev: Vec<String> = vec!["start".into()];
    for s in 0..stages {
        let mut row = Vec::new();
        for w in 0..width {
            let id = format!("n{s}-{w}");
            nodes.push(
                FlowNode::new(id.clone(), format!("Step {}.{}", s + 1, w + 1), kinds[(s + w) % kinds.len()])
                    .status(statuses[(s * 3 + w) % statuses.len()])
                    .detail(format!("{} files", (s + 1) * (w + 2))),
            );
            for p in &prev {
                edges.push(FlowEdge::new(p.clone(), id.clone()));
            }
            row.push(id);
        }
        if s >= 2 {
            edges.push(FlowEdge::new(format!("n{}-0", s - 2), row[0].clone()).label("skip"));
        }
        prev = row;
    }
    (nodes, edges)
}

/// Web `DEMO_BLUEPRINT`: how an A2UI reply reaches the screen.
pub fn demo_blueprint() -> (Vec<BlueprintNode>, Vec<BlueprintGroup>, Vec<BlueprintEdge>, Vec<BlueprintFlow>) {
    use BlueprintKind::*;
    let groups = vec![
        BlueprintGroup::new("host", "Agent host"),
        BlueprintGroup::new("client", "Client app"),
        BlueprintGroup::new("renderer", "Renderer").parent("client"),
    ];
    let nodes = vec![
        BlueprintNode::new("model", "Model", Agent).detail("tool use").group("host"),
        BlueprintNode::new("sdk", "A2UI SDK", Service).detail("catalog").group("host"),
        BlueprintNode::new("tools", "Tool server", External).detail("MCP"),
        BlueprintNode::new("stream", "SSE stream", Stream).detail("JSONL"),
        BlueprintNode::new("processor", "Processor", Function).detail("messages").group("renderer"),
        BlueprintNode::new("registry", "Registry", Service).detail("by type").group("renderer"),
        BlueprintNode::new("data", "Data model", Store).detail("bindings").group("client"),
        BlueprintNode::new("views", "HorizonUI", Library).detail("67 views").group("client"),
    ];
    let edges = vec![
        BlueprintEdge::new("model", "sdk").label("emit()"),
        BlueprintEdge::new("sdk", "stream").label("JSONL"),
        BlueprintEdge::new("model", "tools").label("call").kind(BlueprintEdgeKind::Async),
        BlueprintEdge::new("stream", "processor").label("createSurface"),
        BlueprintEdge::new("processor", "registry").label("type"),
        BlueprintEdge::new("registry", "views").label("Question").kind(BlueprintEdgeKind::Dependency),
        BlueprintEdge::new("processor", "data").label("update"),
        BlueprintEdge::new("data", "stream").label("userAction").kind(BlueprintEdgeKind::Async),
    ];
    let flows = vec![
        BlueprintFlow::new("render", "Render a reply", [
            BlueprintStep::new("model", "sdk", "The model answers with a tool call; the SDK turns it into A2UI messages."),
            BlueprintStep::new("sdk", "stream", "The SDK writes the messages to the stream, one JSON line each."),
            BlueprintStep::new("stream", "processor", "The processor takes the stream's message and opens a surface."),
            BlueprintStep::new("processor", "registry", "The registry finds each component's view by its type."),
            BlueprintStep::new("registry", "views", "HorizonUI draws the Question with its own view."),
        ]),
        BlueprintFlow::new("answer", "Send an answer", [
            BlueprintStep::new("processor", "data", "The user's pick is written to the bound path in the data model."),
            BlueprintStep::new("data", "stream", "The action goes back up the stream with the answer in its context."),
        ]),
    ];
    (nodes, groups, edges, flows)
}

/// The web Blueprint preview's "From push to release" diagram (`YourOwnDiagram`).
pub fn release_blueprint() -> (Vec<BlueprintNode>, Vec<BlueprintGroup>, Vec<BlueprintEdge>, Vec<BlueprintFlow>) {
    use BlueprintKind::*;
    let groups = vec![BlueprintGroup::new("ci", "CI runner"), BlueprintGroup::new("cloud", "Cloud")];
    let nodes = vec![
        BlueprintNode::new("push", "Git push", External).detail("main"),
        BlueprintNode::new("agent", "Review agent", Agent).detail("reads the diff").group("ci"),
        BlueprintNode::new("tests", "Test suite", Function).detail("./build test").group("ci"),
        BlueprintNode::new("queue", "Deploy queue", Stream).detail("FIFO").group("cloud"),
        BlueprintNode::new("db", "Releases", Store).detail("Postgres").group("cloud"),
    ];
    let edges = vec![
        BlueprintEdge::new("push", "agent").label("webhook").kind(BlueprintEdgeKind::Async),
        BlueprintEdge::new("agent", "tests").label("run"),
        BlueprintEdge::new("tests", "queue").label("enqueue"),
        BlueprintEdge::new("queue", "db").label("record").kind(BlueprintEdgeKind::Dependency),
    ];
    let flows = vec![BlueprintFlow::new("release", "Ship a release", [
        BlueprintStep::new("push", "agent", "A push wakes the review agent."),
        BlueprintStep::new("agent", "tests", "The agent runs the tests on the change."),
        BlueprintStep::new("tests", "queue", "A green run queues the deploy."),
    ])];
    (nodes, groups, edges, flows)
}

/// Web `DEMO_QUESTION`: the retry policy.
pub const DEMO_QUESTION_TITLE: &str = "Which retry policy should the payment client use?";
pub const DEMO_QUESTION_DESCRIPTION: &str = "Recommend exponential backoff: the gateway rate-limits bursts of retries.";

pub fn demo_question_options() -> Vec<QuestionOption> {
    vec![
        QuestionOption::new("backoff", "Exponential backoff, 3 tries")
            .recommended(true)
            .effort(Effort::Low)
            .detail("12 lines in `retry.ts`")
            .description("Waits 0.5 s, 1 s, then 2 s; a failed checkout shows its error after at most 3.5 s.")
            .pros(["Stays under the gateway's 10-per-second limit", "Recovers from the usual 1–2 s blips"])
            .cons(["Slowest failure: 3.5 s of spinner", "Needs jitter to avoid synced retries"]),
        QuestionOption::new("fixed", "Fixed 1 s, 5 tries")
            .effort(Effort::Low)
            .description("Simple and predictable; up to 5 s before the error shows, and bursts hit the rate limit."),
        QuestionOption::new("none", "Fail fast, no retry")
            .effort(Effort::Low)
            .description("The error shows at once; on flaky networks about 2 % of checkouts fail."),
    ]
}

pub fn demo_question_thread() -> Vec<ThreadReply> {
    vec![
        ThreadReply::new("You", "Does backoff keep the checkout spinner up longer?").id("q1").meta("rev 1"),
        ThreadReply::new(
            "Agent",
            "Only when a try fails: the spinner reads “Retrying…” after the first timeout, and the error shows by 3.5 s.",
        )
        .id("q2")
        .meta("rev 2")
        .agent(true),
    ]
}

/// The web Question preview's platforms (`SeveralAnswers`).
pub fn platform_options() -> Vec<QuestionOption> {
    vec![
        QuestionOption::new("web", "Web").recommended(true),
        QuestionOption::new("android", "Android").recommended(true),
        QuestionOption::new("ios", "iOS"),
        QuestionOption::new("desktop", "Desktop"),
    ]
}

/// The web Question preview's feature flag choice (`Answered`, `Sending`).
pub fn flag_options() -> Vec<QuestionOption> {
    vec![
        QuestionOption::new("flag", "Behind a flag").description("Roll out to 5 % first."),
        QuestionOption::new("ship", "No flag, ship it").description("One change, no cleanup later."),
    ]
}

const RETRY_CODE: &str = "export async function charge(req: ChargeRequest) {\n  for (let attempt = 1; attempt <= 3; attempt++) {\n    try {\n      return await gateway.post(\"/charges\", req.body, {\n        timeout: 4_000,\n      });\n    } catch (err) {\n      if (!isTimeout(err) || attempt === 3) throw err;\n    }";

/// Web `DEMO_FINDINGS`: the review of the retry change.
pub fn demo_findings() -> Vec<Finding> {
    use FindingSeverity::*;
    vec![
        Finding::new("double-charge", Blocker, "A retry can charge the card twice", "src/payments/retry.ts", 43)
            .end_line(45)
            .reviewer("Reviewer")
            .category("correctness")
            .code(RETRY_CODE, 40)
            .reasoning(
                "The loop retries `gateway.post` after a timeout without an idempotency key. If the gateway took the first \
                 charge but its reply timed out, attempt 2 charges the card again. Make one key per charge, outside the \
                 loop, and send it on every attempt.",
            )
            .fix([
                " export async function charge(req: ChargeRequest) {",
                "+  const key = req.idempotencyKey ?? randomUUID();",
                "   for (let attempt = 1; attempt <= 3; attempt++) {",
                "     try {",
                "       return await gateway.post(\"/charges\", req.body, {",
                "-        timeout: 4_000,",
                "+        timeout: 4_000, headers: { \"Idempotency-Key\": key },",
                "       });",
            ])
            .replies([
                ThreadReply::new("Dana", "Do refunds need the key too?").id("r1").meta("author"),
                ThreadReply::new("Reviewer", "Yes: refunds call the same `post`, so this fix covers them.").id("r2").agent(true),
            ]),
        Finding::new("retry-after", Major, "Backoff ignores the gateway's Retry-After header", "src/payments/retry.ts", 52)
            .reviewer("Reviewer")
            .category("correctness")
            .code("function delay(attempt: number) {\n  return 500 * 2 ** (attempt - 1);\n}", 50)
            .reasoning(
                "A 429 from the gateway says how long to wait in `Retry-After`. The fixed schedule retries sooner and \
                 gets throttled again.",
            ),
        Finding::new("max-attempts", Minor, "Max attempts 3 is written twice, on lines 41 and 47", "src/payments/retry.ts", 41)
            .reviewer("Reviewer")
            .category("maintainability")
            .code(RETRY_CODE, 40)
            .reasoning("Name it once, `MAX_ATTEMPTS`, so the loop and the last-attempt check cannot drift apart."),
        Finding::new("timeout", Nit, "Timeout literal duplicates GATEWAY_TIMEOUT_MS", "src/payments/retry.ts", 44)
            .reviewer("Reviewer")
            .category("style")
            .code(RETRY_CODE, 40)
            .reasoning("`4_000` is `GATEWAY_TIMEOUT_MS` from `config.ts`; use the constant."),
        Finding::new("catch", Minor, "catch swallows errors that are not Error objects", "src/payments/retry.ts", 46)
            .reviewer("Reviewer")
            .category("correctness")
            .status(FindingStatus::Resolved)
            .resolution("Fixed in 3f2c1a9"),
    ]
}

/// The web ReviewFinding preview's SQL findings (`ApplyingFix`).
pub fn sql_findings() -> Vec<Finding> {
    vec![
        Finding::new("inject", FindingSeverity::Major, "Search builds SQL from user input", "src/search/query.ts", 12)
            .reviewer("Reviewer")
            .category("security")
            .code(
                "export function find(term: string) {\n  return db.query(`SELECT * FROM docs WHERE title LIKE '%${term}%'`);\n}",
                11,
            )
            .reasoning("`term` goes into the SQL text as is. Pass it as a parameter.")
            .fix([
                " export function find(term: string) {",
                "-  return db.query(`SELECT * FROM docs WHERE title LIKE '%${term}%'`);",
                "+  return db.query(\"SELECT * FROM docs WHERE title LIKE $1\", [`%${term}%`]);",
                " }",
            ])
            .status(FindingStatus::Applying),
        Finding::new("limit", FindingSeverity::Nit, "No LIMIT on the search query", "src/search/query.ts", 12)
            .status(FindingStatus::Dismissed),
    ]
}
