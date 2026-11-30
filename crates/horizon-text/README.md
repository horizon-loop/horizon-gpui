# horizon-text

Syntax highlighting, incremental markdown parsing and content caches. This crate has no UI components. The chat
(`Markdown`, `CodeBlock`, `StreamedAnswer`), agents (`DiffReview`, `ToolRun`) and editor (`CodeEditor`, `Minimap`,
`Terminal`) crates build on it. The kitchensink page `text` shows every language, the syntax colours and a
streaming demo (`kitchensink run text`).

| Module | What |
| --- | --- |
| `highlight` | `highlight(code, Language) -> Vec<HighlightedLine>`, plus the line-incremental `Highlighter` |
| `markdown` | `MarkdownDoc`: CommonMark + GFM (pulldown-cmark) parsed into top-level `Block`s with stable ids. `append` re-parses only the tail. |
| `cache` | `highlighted`, `styled_code` and `markdown`: app-wide caches keyed by content (a GPUI global) |
| `syntax` | `SyntaxKind` → theme colour (`syntax_color`), lines and inlines → GPUI `TextRun`s |

## Highlighting

```rust
use horizon_text::{highlight, Highlighter, Language, SyntaxKind};

let lines = highlight("fun post() = 1", Language::Kotlin);    // one HighlightedLine per `\n`-separated line
for (text, kind) in lines[0].tokens() { /* "fun" Keyword, " " Plain, "post" Function, ... */ }
```

- `HighlightedLine { text: Arc<str>, spans: Vec<Span { start, end, kind }>, diff: Option<DiffKind> }`. The spans
  tile the line: they are sorted and contiguous, they cover every byte, and adjacent plain runs are merged. An empty
  line has no spans. Joining the lines' text with `\n` gives back the input exactly.
- `SyntaxKind`: `Plain Keyword String Number Comment Doc Function Type Constant Field Annotation Operator Tag`.
  These are the web's 13 kinds. `syntax_color(kind, &cx.theme().color)` maps a kind to its `syn-*` token (`Plain` →
  `fg`).
- `Language`: the web's 11 (`Kotlin TypeScript Tsx JavaScript Python Go Rust Json Bash Diff Plain`) plus `Toml Yaml
  Markdown Css Html Sql Swift`.
  - `Language::from_fence("kt")` reads a fenced block's info string and accepts the web Markdown aliases (`kt ts js
    py sh shell zsh rs jsx`).
  - `Language::from_path("src/RateTable.kt")` picks the language from a file name.
  - `Language::from_name` is the strict lookup: `None` if the name is unknown.
- `Language::Diff`: a whole `@@` line is a `Keyword`. `line.diff` is `Some(Added)` for `+` lines and `Some(Removed)`
  for `-` lines; the `+++` / `---` headers get neither. `diff_background(kind, &colors)` gives the row fill
  (`success-tint` / `danger-tint`).
- **Incremental:** `Highlighter::new(code, lang)` stores the lines and the tokenizer state at every line end.
  - `set_line(ix, text)` and `splice(range, new_lines)` re-highlight from the edit and stop as soon as a line ends in
    the same state as before.
  - They return the range of re-highlighted lines. Lines outside it are untouched, `Arc` included, so per-line
    caches stay valid.
  - An edit inside a line costs one line. Opening or closing a block comment, a triple-quoted string, a backtick
    string or a markdown fence re-highlights only up to where it closes.

## Markdown

```rust
use horizon_text::{MarkdownDoc, BlockKind};

let mut doc = MarkdownDoc::streaming("");             // or MarkdownDoc::parse(full_text)
let splice = doc.append(chunk);                        // re-parses the tail only
list_state.splice(splice.old_range(), splice.inserted); // gpui ListState: one row per block
let splice = doc.finish();                             // stream ended: dangling openers show as typed
```

- **Blocks.** `doc.blocks()` returns `&[Block]`. A `Block` has:
  - `id: BlockId(index)`, stable under appends;
  - `source_range`;
  - `fingerprint: u64`, a content hash to use as a row cache key;
  - `kind: BlockKind`, one of `Paragraph(Inline)`, `Heading { level, text }`, `Quote(Vec<BlockKind>)`,
    `List(List { start, tight, items: [ListItem { task, blocks }] })`, `Code(CodeFence { info, language, code,
    closed })`, `Table(Table { align, head, rows })`, `Rule` or `Html(text)`. HTML is shown as text and never
    interpreted.
- **Inline runs** are resolved at parse time. `Inline { text, runs: [InlineRun { start, end, style: InlineStyle {
  bold, italic, strike, code }, link }] }` holds one string and the runs that tile it.
  - `link` is set only for targets the platform may open, `horizon_core::url::is_openable_url`: `http://`,
    `https://` and `mailto:`. Relative paths, `#` anchors and every other scheme keep their label as plain text (the
    web's `isSafeUrl` also allows relative URLs; a desktop app has no base to resolve them against).
  - To render, call `inline_runs(&inline, &InlineTheme::new(sans, mono, &colors))`, which returns runs for
    `StyledText::new(inline.text.clone()).with_runs(..)`. Bold renders as semibold, code in mono on the `inset`
    fill, links in `accent-fg`.
- **Incremental append.** `append` re-parses from the last stable boundary: the line after the block that precedes
  the last block following a blank line. Lists stay open across blank lines (`5. ` can still join the list above).
  In practice the tail is the last block, or the last list plus what follows it.
  - The result always equals a full parse of the same text. `tests/markdown.rs` checks this at every split point of
    a rich document, in chunked and streaming mode, and on 1,500 random documents built from interacting fragments
    (30,000 passed once).
  - Reference definitions are the one exception to tail-only parsing. Definitions before the tail resolve tail
    links through pulldown's broken-link callback. A definition that appears or changes in the tail triggers one
    full re-parse when an earlier block may use it: its label appears in brackets before the tail. Otherwise it
    only affects the tail. `doc.parse_counts()` reports `(full, tail)` parses.
- **Streaming** (`MarkdownDoc::streaming`): on the last line, an opener that hasn't closed yet (`**`, `*` or a
  backtick) is hidden instead of shown raw. This is the web `hideDangling`. Text inside an open code fence and fence
  lines themselves are left alone. `CodeFence::closed` is false until the closing fence arrives. `doc.stable_len()`
  is the number of blocks that appended text can no longer change.
- `set_source(text)`: if `text` extends the current source it is an append; otherwise it is a full parse diffed
  against the old blocks (common prefix kept).

## Caches

`highlighted(code, lang, cx) -> Arc<[HighlightedLine]>`, `styled_code(code, lang, &font, cx) -> Arc<StyledCode>` and
`markdown(source, cx) -> Arc<MarkdownDoc>` are hash lookups backed by an app-wide `TextCache` global. A lookup
compares the full text, so it never returns a false hit, and the least recently used entries are evicted beyond 512
entries or 16 MB of text per cache. Call them from `render`: the first call computes and every later call with the
same text costs one hash and one compare. `styled_code` is keyed by language, font and the theme's syntax colours,
so a theme switch adds a new entry and never repaints with stale colours. `TextCache::global(cx).code.stats()`
reports hits, misses and evictions.

Don't send text that is still streaming through the caches: every chunk is new content and would fill them with
prefixes. Keep a `MarkdownDoc` or a `Highlighter` in the view and append to it. Highlight an unclosed fence directly
(`styled_code_from_lines(&highlight(..), ..)`) and switch to `styled_code` once `closed`.

`CodeText::new(text, runs)` is the unwrapped (`nowrap`) code text to paint those runs with: `StyledText`'s layout
and paint, but its shaping lives in an app-wide `ShapedLines` global instead of GPUI's one-frame line cache. Every
font run (one per colour) is shaped alone and kept by (size, font, text), and each line's assembled layout by
(size, text, runs), neither keyed by colour. A page switched back to, rows scrolled back in, or new code made of
tokens seen before shape nothing (a highlighted JetBrains Mono line is 300-400 µs of CoreText shaping otherwise).
Wrapped code stays a `StyledText`.

## For wave C

| Component | Use |
| --- | --- |
| chat `Markdown` | `markdown(source, cx)` for finished messages, or a `MarkdownDoc` the message owns. Render one `list()` row per `Block`, keyed by `fingerprint`. Paragraphs and headings are one `StyledText` with `inline_runs`. Fences use `Language` from `CodeFence::language` and `styled_code` once `closed`. See `kitchensink/src/sections/text/stream.rs` (`block_element`, `code_block`, `table_element`) for the web sizes. |
| chat `CodeBlock` | `styled_code(code, lang, &font(theme.font.mono), cx)` gives one `StyledText` for the whole body (mono `sm` / 20 px line height, `py 10 px 12`, inset card, panel header 32 px). The diff variant iterates `highlighted(code, Language::Diff, cx)` lines and fills rows with `diff_background`. |
| chat `StreamedAnswer` | `MarkdownDoc::streaming("")`, then `append` per chunk and `list_state.splice(splice.old_range(), splice.inserted)` with `FollowMode::Tail`; `finish()` at the end. The web caret and tail fade attach to the last block. Measured below: 1.6 µs per append, flat in document length. |
| agents `DiffReview` | `highlight(code, Language::Diff)` for unified diffs. For syntax colours inside a hunk, highlight the file's language per side and keep `line.diff` for the fill. |
| agents `ToolRun` | Result kinds follow the web `RESULT_LANGUAGE`: `text` → `Plain`, `code` → `Kotlin`, `diff` → `Diff`, `json` → `Json`. Use `styled_code` for finished output and `Highlighter::splice` while output streams in. |
| editor `CodeEditor` | One `Highlighter` per buffer. On each edit call `splice(changed_lines, new_lines)` and `list_state.remeasure_items` / `splice` on the returned range. Rows (a `uniform_list`) render `code_runs(&line, &mono, &colors)`. |
| editor `Minimap` | Read `highlighter.lines()` spans directly: one coloured rect per span from `syntax_color`, all drawn as one path or canvas, never one element per span. |
| editor `Terminal` | Plain text: the Terminal brings its own ANSI parsing. Only `syntax_color` / theme tokens apply. |

## Engine decision: a hand tokenizer

The engines were benchmarked on real 2,000-line files (Kotlin from an Android app, zod `schemas.ts`, horizon-ui
`*.tsx`, chai, CPython `argparse.py`, Go `net/http/server.go`, regex-syntax, Homebrew shell, a git diff, merged
`package.json`). The machine was loaded by other agents, so the numbers are minima over 15 to 101 runs, release
build, Apple Silicon. The benchmark harness lives outside the repo.

| | tree-sitter 0.27 + highlight queries | syntect 5.3 + two-face (fancy / onig) | **hand (this crate)** |
| --- | --- | --- | --- |
| Full highlight, 2,000 lines (Kotlin / TS / TSX / Python / Rust / JSON) | 10.4 / 6.8 / 15.8 / 5.9 / 4.5 / 2.9 ms | fancy 43.6 / 363 / 596 / 116 / 109 / 10.9 ms; onig 16.5 / 71 / 131 / 37 / 27 / 10.7 ms | **0.51 / 0.44 / 0.73 / 0.39 / 0.36 / 0.30 ms** |
| One edited line (Kotlin / TS / Python, word edit at line ~1,000) | 1.57 / 0.48 / 0.87 ms (edit + incremental parse + ranged query; 25 / 19 / 331 lines re-queried) | 18 / 853 / 89 µs (cached per-line states) | **0.2 / 0.6 / 0.3 µs** (1 line) |
| Setup | 95 ms for the 10 required languages (310 ms with Swift's queries) | 0.6 ms load + 19 to 421 ms lazy regex compile per language | 0.03 ms (all 17) |
| Clean build | 39 CPU-s, 35 crates, needs a C toolchain | 27 to 39 CPU-s, 30 crates | 0.9 CPU-s, 0 deps |
| Stripped binary Δ | +13.3 MB (10 languages), +20.7 MB (17) | +2.7 MB (fancy), +1.6 MB (onig) | **+33 KB** |
| Licence | MIT (all grammars) | MIT, but the core syntaxes are under Sublime HQ's custom licence and 66 embedded syntaxes need attribution | MIT OR Apache-2.0 (ours) |
| Coverage | all 17 (Kotlin via `tree-sitter-kotlin-sg`; the fwcd crate pins tree-sitter < 0.23) | all 17 with two-face | all 17 |

Correctness:

- **Ours matches the web.** It reproduces `horizon-ui/src/lib/highlight.ts` token for token on fixtures for all 10
  web languages (`tests/highlight.rs` compares against the web tokenizer's own output, regenerated by
  `tests/fixtures/gen-expected.mjs`). So native and web code blocks colour identically.
- **tree-sitter is structurally better but needed curation.** It gets string interpolation, JSX attributes and
  calls right. But the Kotlin grammar produced 73 ERROR nodes on real Kotlin, and an edit cost 1.6 to 2.2 ms. Its
  bundled queries are last-match-wins in tree-sitter-highlight 0.27, so JSON keys came out as `string` and
  `function Counter` as `type`.
- **syntect is too slow**, with a weak Kotlin grammar.
- **The hand tokenizer is lexical.** Known misreads, shared with the web:
  - no string interpolation;
  - TSX `useState<number>(…)` reads `<number` as a tag;
  - Bash `*.txt` reads `txt` as a field and `$((` as a function;
  - capitalised Compose functions read as types;
  - Rust primitive types are plain.

That trade-off and an engine 10 to 20 times faster (35 to 800 times against syntect) decided it. The highlighter
sits behind `highlight` / `Highlighter`, so a tree-sitter backend could replace it later for the editor without
changing callers.

Markdown uses pulldown-cmark 0.13 (MIT; `default-features = false`, no HTML renderer). On a 1,035-character answer
it takes 7.4 µs for a full parse. Streaming that answer in 3-character appends costs 1.58 µs per append. On 10× and
40× longer documents an append stays at 1.67 µs and 1.64 µs, while re-parsing the whole prefix per append costs 43 µs
and 158 µs (release; `measure_engine` on the kitchensink page prints this machine's numbers).

## Tests

`cargo test -p horizon-text`:

- `tests/highlight.rs`:
  - web parity on the 10 fixtures;
  - spot checks for the 7 extra languages;
  - round-trip and tiling for every language on every fixture;
  - incremental edits equal a full highlight (5 edit kinds at every line, every fixture, plus three fixtures in all
    18 languages);
  - one-line edits touch one line;
  - linear time on 50,000 escaped quotes.
- `tests/markdown.rs`:
  - an append at every split point equals a full parse;
  - chunked and streaming appends equal fresh parses, and the splices replay the block list;
  - the random-document fuzz;
  - tail-only parsing, reference definitions arriving later (and no full re-parse for ones no earlier block uses),
    block shapes of the web demo answer, inline runs and openable links, dangling openers, `set_source` diffs.
- `tests/cache.rs`:
  - cache hits share the `Arc`;
  - a theme switch misses `styled_code`;
  - LRU and byte-budget eviction, tags.
