//! One short sample per language for the highlighting gallery, and the streamed answer.

use horizon_text::Language;

pub struct Sample {
    pub file: &'static str,
    pub language: Language,
    pub code: &'static str,
}

pub const SAMPLES: &[Sample] = &[
    Sample {
        file: "RateTable.kt",
        language: Language::Kotlin,
        code: r#"/** Looks up exchange rates; fails fast. */
@JvmInline
data class RateTable(private val rates: Map<String, BigDecimal>) {
    fun lookup(currency: String): BigDecimal? = rates[currency]
}

fun post(invoice: Invoice): Receipt {
    val rate = rateTable.lookup(invoice.currency)
        ?: throw MissingRateException("no rate: ${invoice.currency}")
    return ledger.record(invoice, rate, MAX_RETRIES)
}"#,
    },
    Sample {
        file: "post.ts",
        language: Language::TypeScript,
        code: r#"import { Ledger, type Receipt } from "./ledger";

/** Posts an invoice. */
export async function post(invoice: Invoice): Promise<Receipt> {
  const rate = rateTable.lookup(invoice.currency) ?? 1.0;
  if (rate <= 0) throw new MissingRateError(`no rate for ${invoice.currency}`);
  // round to cents
  return ledger.record({ ...invoice, total: invoice.amount * rate }, MAX_RETRIES);
}"#,
    },
    Sample {
        file: "DeployCard.tsx",
        language: Language::Tsx,
        code: r#"export function DeployCard({ title, onRun }: Props) {
  const [open, setOpen] = useState(false);
  return (
    <Card className="hz-card" onClick={() => setOpen(!open)}>
      <Text.Title size={16}>{title}</Text.Title>
      <Button variant="primary" onClick={onRun}>Run</Button>
    </Card>
  );
}"#,
    },
    Sample {
        file: "useStream.js",
        language: Language::JavaScript,
        code: r#"// Stream text into the page, two characters per tick.
export function useStream(opts) {
  const { text, charsPerTick = 2 } = opts;
  let n = 0;
  const id = setInterval(() => {
    n = Math.min(text.length, n + charsPerTick);
    if (n >= text.length) clearInterval(id);
  }, 16);
  return typeof id === "number" ? id : null;
}"#,
    },
    Sample {
        file: "rates.py",
        language: Language::Python,
        code: r#"@dataclass(frozen=True)
class RateTable:
    """Exchange rates per currency."""
    rates: dict[str, float]

    def lookup(self, currency: str) -> float | None:
        # fails fast instead of falling back to 1.0
        return self.rates.get(currency, None)

async def post(invoice, table=RateTable({})):
    if (rate := await table.lookup(invoice.currency)) is None:
        raise MissingRate(f"no rate for {invoice.currency!r}")"#,
    },
    Sample {
        file: "rates.go",
        language: Language::Go,
        code: r#"// ErrMissing is returned when no rate exists.
var ErrMissing = errors.New("missing rate")

func (t *RateTable) Lookup(currency string) (float64, error) {
	rate, ok := t.rates[currency]
	if !ok {
		return 0, fmt.Errorf("%w: %s", ErrMissing, currency)
	}
	defer t.mu.RUnlock()
	return rate * 1.5e2, nil
}"#,
    },
    Sample {
        file: "rates.rs",
        language: Language::Rust,
        code: r#"/// Looks up exchange rates.
#[derive(Clone, Debug)]
pub struct RateTable {
    rates: HashMap<String, f64>,
}

impl RateTable {
    pub fn lookup(&self, currency: &str) -> Option<f64> {
        // fails fast
        self.rates.get(currency).copied()
    }
}"#,
    },
    Sample {
        file: "package.json",
        language: Language::Json,
        code: r#"{
  "name": "horizon-ui",
  "version": "1.4.0",
  "private": true,
  "workspaces": ["packages/*"],
  "engines": { "node": ">=20", "ratio": 0.5 },
  "license": null
}"#,
    },
    Sample {
        file: "deploy.sh",
        language: Language::Bash,
        code: r#"#!/usr/bin/env bash
set -euo pipefail
# Build every crate, stop on the first failure.
export TARGET="${CARGO_TARGET_DIR:-/tmp/target}"
for crate in core text chat; do
  echo "building $crate"
  cargo build -p "horizon-$crate" || exit 1
done"#,
    },
    Sample {
        file: "RateTable.kt.diff",
        language: Language::Diff,
        code: r#"--- a/RateTable.kt
+++ b/RateTable.kt
@@ -1,4 +1,4 @@ class RateTable
 fun lookup(currency: String): BigDecimal? =
-    rates[currency] ?: defaultRate
+    rates[currency]
 }"#,
    },
    Sample {
        file: "notes.txt",
        language: Language::Plain,
        code: "Plain text keeps one colour.\nRates are looked up per currency; missing rates fail fast.",
    },
    Sample {
        file: "Cargo.toml",
        language: Language::Toml,
        code: r#"[package]
name = "horizon-text"   # syntax + markdown
edition = "2024"

[dependencies]
pulldown-cmark = { version = "0.13", default-features = false }
rustc-hash = "2""#,
    },
    Sample {
        file: "ci.yml",
        language: Language::Yaml,
        code: r#"name: ci
on:
  push:
    branches: [main] # every push
jobs:
  test:
    runs-on: macos-15
    steps:
      - run: cargo test --workspace"#,
    },
    Sample {
        file: "README.md",
        language: Language::Markdown,
        code: r#"# horizon-text
Syntax highlighting and **incremental** markdown.

- `highlight(code, Language)` → lines of spans
- See [the plan](docs/plan.md)

```rust
let doc = MarkdownDoc::streaming("");
```"#,
    },
    Sample {
        file: "card.css",
        language: Language::Css,
        code: r#"/* Card surface */
.hz-card:hover {
  background: #f6f7f9;
  border-radius: 14px;
  box-shadow: 0 1px 2px rgb(0 0 0 / 0.08) !important;
}
@media (prefers-reduced-motion: reduce) { .hz-card { transition: none; } }"#,
    },
    Sample {
        file: "index.html",
        language: Language::Html,
        code: r#"<!-- the web fidelity host -->
<div id="story" class="hz-root" data-theme="light">
  <button type="button" disabled>Save</button>
  <a href="https://example.com">Docs</a>
</div>"#,
    },
    Sample {
        file: "ledger.sql",
        language: Language::Sql,
        code: r#"-- invoices without a rate
SELECT i.id, i.currency, count(*) AS n
FROM invoices i
LEFT JOIN rates r ON r.currency = i.currency
WHERE r.currency IS NULL AND i.total > 100
GROUP BY i.id, i.currency;"#,
    },
    Sample {
        file: "RateTable.swift",
        language: Language::Swift,
        code: r#"/// Looks up exchange rates.
@MainActor
struct RateTable {
    let rates: [String: Double]
    func lookup(_ currency: String) throws -> Double {
        guard let rate = rates[currency] else { throw RateError.missing(currency) }
        return rate
    }
}"#,
    },
];

/// The streamed answer: the web demo answer plus the constructs a chat answer uses.
pub const ANSWER: &str = r#"I moved the rate handling in **InvoiceService.kt** onto `RateTable`. `post()` now fails fast when a rate is missing instead of falling back to 1.0.

### What changed

- Removed the inline rate map and the `defaultRate` fallback
- `post()` calls `rateTable.lookup(currency)` and throws `MissingRateException`
- Added a test for the *missing-rate* path

```kotlin
fun post(invoice: Invoice): Receipt {
    val rate = rateTable.lookup(invoice.currency)
        ?: throw MissingRateException(invoice.currency)
    return ledger.record(invoice, rate)
}
```

| File | Change | Lines |
|:---|:---|---:|
| InvoiceService.kt | use RateTable | 12 |
| InvoiceServiceTest.kt | missing-rate test | 40 |

> A missing rate used to be silent. Check the ledger export before deploying.

1. Run `InvoiceServiceTest`
2. Deploy to ~~production~~ staging first
3. Watch the [ledger dashboard](https://docs.example.com/ledger)

- [x] Tests pass
- [ ] Ledger export checked

Details are in the [rate table notes](https://docs.example.com/billing/rate-table)."#;
