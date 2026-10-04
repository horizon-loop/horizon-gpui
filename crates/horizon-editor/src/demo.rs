//! The web demo fixtures (`shell/fixtures.ts`): what the web components show with no content props. The kitchensink
//! stories port the web previews with them.

use crate::ansi::{TerminalLine, TerminalTone};
use crate::line::{CodeLine, VcsMarker, code_lines};
use horizon_text::Language;

/// Web `DEMO_CODE`: the sample source shown by CodeEditor and Minimap.
pub const CODE: &str = r#"@Service
class InvoiceService(
    private val rates: RateTable,
    private val ledger: Ledger,
) {

    /** Converts and posts a single line item. */
    fun post(item: LineItem, currency: String): Receipt {
        val rate = rates.lookup(currency)
            ?: error("no rate for $currency")
        val amount = item.minor * rate.factor
        return ledger.record(amount, currency)
    }

    companion object {
        // hard ceiling, see billing RFC-114
        const val MAX_MINOR = 50_000_00
    }
}"#;

/// Web `DEMO_EDITOR_STATE.caretLine`.
pub const CARET_LINE: usize = 11;

/// Web preview `CodeEditor.tsx` `DIFF_SAMPLE` (lines 9-13 of a diff).
pub const DIFF_SAMPLE: &str = r#"fun post(item: LineItem, currency: String): Receipt {
    val rate = rates.lookup(currency)
        ?: return Receipt.empty()
        ?: error("no rate for $currency")
    val amount = item.minor * rate.factor"#;

/// Web preview `Minimap.tsx` `RATE_TABLE`.
pub const RATE_TABLE: &str = r#"class RateTable(private val source: RateSource) {
    private val cache = ConcurrentHashMap<String, Rate>()

    fun lookup(currency: String): Rate? =
        cache[currency] ?: source.fetch(currency)?.also { cache[currency] = it }

    fun refresh(at: Instant) {
        cache.clear()
        source.all(at).forEach { cache[it.currency] = it }
    }

    fun factorFor(currency: String, date: LocalDate): Double {
        val rate = lookup(currency) ?: throw MissingRateException(currency)
        return rate.factorOn(date)
    }
}"#;

/// Web preview `Terminal.tsx` `AnsiOutput`.
pub const ANSI_SAMPLE: &str = "\u{1b}[1;32mPASS\u{1b}[0m InvoiceServiceTest\n\u{1b}[1;31mFAIL\u{1b}[0m RateTableTest \u{1b}[2m(12 ms)\u{1b}[0m\n\u{1b}[33mwarn\u{1b}[0m 1 test skipped\n\u{1b}[94minfo\u{1b}[0m watching for changes\n\u{1b}[90mlast run 10:42:07\u{1b}[0m";

/// Web `DEMO_EDITOR_STATE.breakpoints`.
pub const BREAKPOINTS: [usize; 1] = [8];
/// Web Terminal demo `cwd`.
pub const CWD: &str = "~/kotlin-service";

/// Web `DEMO_CODE_LINES`: [`CODE`] highlighted as Kotlin, VCS markers on lines 8-10 and a ghost suggestion on its
/// own line 12.
pub fn code() -> Vec<CodeLine> {
    let mut lines: Vec<CodeLine> = code_lines(CODE, Language::Kotlin)
        .into_iter()
        .enumerate()
        .map(|(i, line)| match i {
            7 | 8 => line.marker(VcsMarker::Modified),
            9 => line.marker(VcsMarker::Added),
            _ => line,
        })
        .collect();
    lines.insert(11, CodeLine::ghost_only("        require(amount <= MAX_MINOR)"));
    lines
}

/// Web `DEMO_TERMINAL`: a test run with passing and failing lines.
pub fn terminal() -> Vec<TerminalLine> {
    use TerminalTone::*;
    vec![
        TerminalLine::command("./build test"),
        TerminalLine::new("Compiling 14 sources").tone(Muted),
        TerminalLine::new("\u{2713} InvoiceServiceTest \u{203A} posts a converted line item  (42 ms)").tone(Success),
        TerminalLine::new("\u{2713} InvoiceServiceTest \u{203A} rounds half up  (18 ms)").tone(Success),
        TerminalLine::new("\u{2717} InvoiceServiceTest \u{203A} missing rate throws MissingRateException").tone(Danger),
        TerminalLine::new("    expected MissingRateException, but nothing was thrown").tone(Danger),
        TerminalLine::new("    at InvoiceService.post (InvoiceService.kt:10)").tone(Muted),
        TerminalLine::new("! 1 test skipped: LegacyAdapterTest").tone(Warning),
        TerminalLine::new("6 checks \u{00B7} 5 ok \u{00B7} 1 failed").tone(Info),
        TerminalLine::new("Apollo can suggest a fix for the failing test").tone(Accent),
        TerminalLine::new(""),
    ]
}
