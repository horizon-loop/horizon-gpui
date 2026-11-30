//! Markdown: incremental appends equal a full parse at every split point (finished and streaming), splices replay
//! the block list, inline runs, openable links, and the web Markdown's block shapes.

use horizon_text::{TableAlign, Block, BlockKind, BlockSplice, InlineStyle, Language, MarkdownDoc};

/// Every construct the model knows, plus the cases where text arriving later changes what came before (setext
/// headings, tables from paragraphs, lazy continuation, list looseness, reference definitions after their use).
const DOC: &str = r#"I moved the rate handling in **InvoiceService.kt** onto `RateTable`. `post()` now fails fast when a rate is missing instead of falling back to 1.0.

### What changed

- Removed the inline rate map and the `defaultRate` fallback
- `post()` calls `rateTable.lookup(currency)` and throws `MissingRateException`
- Added a test for the missing-rate path

```kotlin
fun post(invoice: Invoice): Receipt {
    val rate = rateTable.lookup(invoice.currency)
        ?: throw MissingRateException(invoice.currency)
    return ledger.record(invoice, rate)
}
```

| File | Change | Lines |
|:---|:---:|---:|
| InvoiceService.kt | use RateTable | 12 |
| InvoiceServiceTest.kt | missing-rate test | 40 |

> A missing rate used to be silent. Check the ledger export before deploying.
lazily continued quote with *emphasis*

Setext heading
==============

1. First, ***both*** and ~~struck~~
2. Second with a [reference link][notes] and a [bad link](javascript:alert(1))

   still the second item (loose list)

- [x] done task
- [ ] open task
  - nested bullet

---

    indented code
    block

<div class="raw">html is shown as text</div>

Hard break at the end of this line  
and the next. Details are in the [rate table notes](https://docs.example.com/billing/rate-table).

[notes]: https://docs.example.com/notes "Notes"

Final paragraph with ``code with ` backtick`` and an autolink <https://example.com>.
"#;

fn same_blocks(a: &[Block], b: &[Block], context: &str) {
    assert_eq!(a.len(), b.len(), "{context}: block count\n{a:#?}\n{b:#?}");
    for (x, y) in a.iter().zip(b) {
        assert_eq!(x, y, "{context}");
    }
}

/// Char boundaries of `text`, every `step` chars.
fn boundaries(text: &str, step: usize) -> Vec<usize> {
    let mut out: Vec<usize> = text.char_indices().map(|(i, _)| i).step_by(step).collect();
    out.push(text.len());
    out
}

#[test]
fn append_at_every_split_equals_full_parse() {
    let full = MarkdownDoc::parse(DOC);
    for at in boundaries(DOC, 1) {
        let mut doc = MarkdownDoc::parse(&DOC[..at]);
        doc.append(&DOC[at..]);
        same_blocks(doc.blocks(), full.blocks(), &format!("split at {at}"));
    }
}

/// Streams the document in chunks; after every chunk the blocks equal a fresh parse of the text so far, and the
/// reported splices replay the block list.
fn stream(chunk: usize, streaming: bool) {
    let mut doc = if streaming { MarkdownDoc::streaming("") } else { MarkdownDoc::parse("") };
    let mut mirror: Vec<u64> = Vec::new();
    let mut prev = 0;
    for at in boundaries(DOC, chunk).into_iter().skip(1) {
        let splice = doc.append(&DOC[prev..at]);
        prev = at;
        let fresh = if streaming { MarkdownDoc::streaming(&DOC[..at]) } else { MarkdownDoc::parse(&DOC[..at]) };
        same_blocks(doc.blocks(), fresh.blocks(), &format!("chunk {chunk}, streamed to {at}"));
        replay(&mut mirror, splice, doc.blocks());
    }
    if streaming {
        let splice = doc.finish();
        replay(&mut mirror, splice, doc.blocks());
    }
    same_blocks(doc.blocks(), MarkdownDoc::parse(DOC).blocks(), &format!("chunk {chunk}, finished"));
}

fn replay(mirror: &mut Vec<u64>, splice: BlockSplice, blocks: &[Block]) {
    let inserted = blocks[splice.new_range()].iter().map(|b| b.fingerprint);
    mirror.splice(splice.old_range(), inserted);
    let fingerprints: Vec<u64> = blocks.iter().map(|b| b.fingerprint).collect();
    assert_eq!(*mirror, fingerprints, "splice replays the block list");
    for (ix, block) in blocks.iter().enumerate() {
        assert_eq!(block.id.0 as usize, ix, "ids are positions");
    }
}

#[test]
fn chunked_appends_equal_full_parse() {
    for chunk in [1, 2, 3, 7, 16, 64] {
        stream(chunk, false);
    }
}

#[test]
fn streaming_appends_equal_streaming_parse() {
    for chunk in [1, 3, 16] {
        stream(chunk, true);
    }
}

#[test]
fn appends_reparse_only_the_tail() {
    let text = DOC.split("[notes]:").next().unwrap();
    let mut doc = MarkdownDoc::streaming("");
    let mut prev = 0;
    for at in boundaries(text, 5).into_iter().skip(1) {
        let stable = doc.stable_len();
        let splice = doc.append(&text[prev..at]);
        prev = at;
        assert!(splice.start >= stable, "stable blocks never change: {splice:?}, {stable} stable");
        assert!(doc.blocks().len() - doc.stable_len() <= 3, "the tail is short (a list run plus what follows it)");
    }
    let (full, tail) = doc.parse_counts();
    assert_eq!(full, 1, "no full re-parse without reference definitions");
    assert!(tail > 100);
    // Stable blocks keep their content (and so their cache keys) across appends.
    let stable: Vec<u64> = doc.blocks()[..doc.stable_len()].iter().map(|b| b.fingerprint).collect();
    doc.append("\n\nMore text.");
    let after: Vec<u64> = doc.blocks()[..stable.len()].iter().map(|b| b.fingerprint).collect();
    assert_eq!(stable, after);
}

#[test]
fn reference_definitions_arriving_later_resolve_earlier_links() {
    let mut doc = MarkdownDoc::parse("See [notes][n].\n\nMore.\n\n");
    let link = |doc: &MarkdownDoc| match &doc.blocks()[0].kind {
        BlockKind::Paragraph(inline) => inline.runs.iter().find_map(|r| r.link.clone()),
        _ => None,
    };
    assert_eq!(link(&doc), None);
    doc.append("[n]: https://example.com/notes\n");
    assert_eq!(link(&doc).as_deref(), Some("https://example.com/notes"));
    // Later appends resolve through the stored definitions without a full re-parse.
    let (full, _) = doc.parse_counts();
    doc.append("\n[again][n]");
    assert_eq!(doc.parse_counts().0, full);
    match &doc.blocks().last().unwrap().kind {
        BlockKind::Paragraph(inline) => {
            assert_eq!(inline.runs[0].link.as_deref(), Some("https://example.com/notes"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn definitions_no_earlier_block_uses_do_not_reparse_in_full() {
    // A definition before every paragraph that cites it: no block before a definition uses its label, so streaming
    // never re-parses the whole text (one full re-parse per definition made this quadratic).
    let mut text = String::from("Intro that cites [the summary][late].\n\n");
    for i in 0..200 {
        text.push_str(&format!("[s{i}]: https://example.com/s/{i} \"Source {i}\"\n\n"));
        text.push_str(&format!("Paragraph {i} cites [source {i}][s{i}] and [a link](https://example.com/{i}).\n\n"));
    }
    let mut doc = MarkdownDoc::streaming("");
    let mut prev = 0;
    for at in boundaries(&text, 7).into_iter().skip(1) {
        doc.append(&text[prev..at]);
        prev = at;
    }
    let (full, tail) = doc.parse_counts();
    assert_eq!(full, 1, "only the first parse is full");
    assert!(tail > 1000);
    // A definition the intro uses re-parses in full (its label is in an earlier block), and then resolves it.
    doc.append("[late]: https://example.com/late\n");
    doc.finish();
    assert!(doc.parse_counts().0 > full);
    text.push_str("[late]: https://example.com/late\n");
    same_blocks(doc.blocks(), MarkdownDoc::parse(&text).blocks(), "streamed with definitions");
    let links = |ix: usize| match &doc.blocks()[ix].kind {
        BlockKind::Paragraph(inline) => inline.runs.iter().filter_map(|r| r.link.clone()).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    assert_eq!(links(0), ["https://example.com/late"]);
    assert_eq!(links(200), ["https://example.com/s/199", "https://example.com/199"]);
}

#[test]
fn web_demo_answer_block_shapes() {
    let doc = MarkdownDoc::parse(DOC);
    let kinds: Vec<&str> = doc
        .blocks()
        .iter()
        .map(|b| match &b.kind {
            BlockKind::Paragraph(_) => "p",
            BlockKind::Heading { .. } => "h",
            BlockKind::Quote(_) => "quote",
            BlockKind::List(_) => "list",
            BlockKind::Code(_) => "code",
            BlockKind::Table(_) => "table",
            BlockKind::Rule => "rule",
            BlockKind::Html(_) => "html",
        })
        .collect();
    assert_eq!(
        kinds,
        ["p", "h", "list", "code", "table", "quote", "h", "list", "list", "rule", "code", "html", "p", "p"]
    );
    let blocks = doc.blocks();
    match &blocks[1].kind {
        BlockKind::Heading { level, text } => assert_eq!((*level, &*text.text), (3, "What changed")),
        other => panic!("{other:?}"),
    }
    match &blocks[2].kind {
        BlockKind::List(list) => {
            assert_eq!((list.start, list.tight, list.items.len()), (None, true, 3));
        }
        other => panic!("{other:?}"),
    }
    match &blocks[3].kind {
        BlockKind::Code(code) => {
            assert_eq!(code.language, Language::Kotlin);
            assert!(code.closed);
            assert!(code.code.starts_with("fun post(") && code.code.ends_with('}'));
        }
        other => panic!("{other:?}"),
    }
    match &blocks[4].kind {
        BlockKind::Table(table) => {
            assert_eq!(table.align, [TableAlign::Left, TableAlign::Center, TableAlign::Right]);
            assert_eq!(table.head.iter().map(|c| &*c.text).collect::<Vec<_>>(), ["File", "Change", "Lines"]);
            assert_eq!(table.rows.len(), 2);
        }
        other => panic!("{other:?}"),
    }
    match &blocks[7].kind {
        BlockKind::List(list) => assert_eq!((list.start, list.tight), (Some(1), false)),
        other => panic!("{other:?}"),
    }
    match &blocks[8].kind {
        BlockKind::List(list) => {
            assert_eq!(list.items.iter().map(|i| i.task).collect::<Vec<_>>(), [Some(true), Some(false)]);
            assert!(matches!(list.items[1].blocks.last(), Some(BlockKind::List(_))), "nested list");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn inline_runs_resolve_styles_and_openable_links() {
    let doc = MarkdownDoc::parse(
        "A **bold** *it* ***both*** ~~gone~~ `code` [ok](https://x.example) [rel](docs/a) [bad](javascript:alert(1)).",
    );
    let BlockKind::Paragraph(inline) = &doc.blocks()[0].kind else { panic!() };
    let pieces: Vec<(&str, InlineStyle, Option<&str>)> =
        inline.pieces().map(|(text, run)| (text, run.style, run.link.as_deref())).collect();
    let plain = InlineStyle::default();
    let bold = InlineStyle { bold: true, ..plain };
    let italic = InlineStyle { italic: true, ..plain };
    assert_eq!(
        pieces,
        [
            ("A ", plain, None),
            ("bold", bold, None),
            (" ", plain, None),
            ("it", italic, None),
            (" ", plain, None),
            ("both", InlineStyle { bold: true, italic: true, ..plain }, None),
            (" ", plain, None),
            ("gone", InlineStyle { strike: true, ..plain }, None),
            (" ", plain, None),
            ("code", InlineStyle { code: true, ..plain }, None),
            (" ", plain, None),
            ("ok", plain, Some("https://x.example")),
            (" rel bad.", plain, None),
        ]
    );
    // Runs tile the text.
    let mut at = 0;
    for run in &inline.runs {
        assert_eq!(run.start, at);
        at = run.end;
    }
    assert_eq!(at as usize, inline.text.len());
}

#[test]
fn streaming_hides_dangling_openers() {
    let mut doc = MarkdownDoc::streaming("Fails **fa");
    let text = |doc: &MarkdownDoc| match &doc.blocks()[0].kind {
        BlockKind::Paragraph(inline) => inline.text.to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(text(&doc), "Fails fa");
    doc.append("st** now `po");
    assert_eq!(text(&doc), "Fails fast now po");
    doc.append("st()`");
    assert_eq!(text(&doc), "Fails fast now post()");
    // Inside an open fence everything is literal.
    let mut doc = MarkdownDoc::streaming("```kotlin\nval s = \"**\"");
    match &doc.blocks()[0].kind {
        BlockKind::Code(code) => assert_eq!((&*code.code, code.closed), ("val s = \"**\"", false)),
        other => panic!("{other:?}"),
    }
    doc.append("\n```");
    match &doc.blocks()[0].kind {
        BlockKind::Code(code) => assert!(code.closed),
        other => panic!("{other:?}"),
    }
    // Finishing shows a dangling opener as typed.
    let mut doc = MarkdownDoc::streaming("2 * 3");
    doc.finish();
    assert_eq!(text(&doc), "2 * 3");
}

#[test]
fn set_source_diffs_against_the_old_blocks() {
    let mut doc = MarkdownDoc::parse("# A\n\nOne.\n\nTwo.\n");
    let splice = doc.set_source("# A\n\nOne.\n\nTwo!\n");
    assert_eq!(splice, BlockSplice { start: 2, removed: 1, inserted: 1 });
    let splice = doc.set_source("# A\n\nOne.\n\nTwo!\n\nThree.");
    assert_eq!(splice, BlockSplice { start: 3, removed: 0, inserted: 1 }, "an extension is an append");
}


/// Random documents from fragments that interact across lines (tables, setext underlines, lazy continuation, list
/// items after blank lines, reference definitions, fences, HTML blocks, dangling openers), streamed in random
/// chunks: after every chunk the blocks equal a fresh parse. 30,000 cases passed once; the suite runs 1,500.
const FRAGMENTS: &[&str] = &[
    "Para text with **bold", "and *it*", "| a | b |", "|---|---|", "| 1 | 2 |", "|", "> quote", "lazy", "- item", "  - nested",
    "1. one", "2) two", "```rust", "```", "~~~", "    indented", "# H1", "Setext", "===", "---", "***", "<div>", "</div>",
    "<!-- c -->", "[r]: https://e.x", "[link][r]", "[r]", "- [ ] task", "`code", "text`", "", "  ", "\\", "<https://a.b>",
    "* star", "+ plus", "> - quoted item", ">", "    ", "5. five", "<pre>", "</pre>", "| x |", ":---", "a|b", "1.", "-", "2.", "10) ten", "  continued", "   - deep", "> > nested", "> ```", "```py", "<script>", "</script>", "**", "*", "~~x~~", "[x]: <a b> \"t\"", "  [r]: https://f.g", "| c | d |\n|:-:|--|",
];

#[test]
fn random_documents_stream_like_a_full_parse() {
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut rnd = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) as usize) % n
    };
    for case in 0..1500 {
        let mut text = String::new();
        for _ in 0..(3 + rnd(14)) {
            text.push_str(FRAGMENTS[rnd(FRAGMENTS.len())]);
            text.push_str(["\n", "\n", "\n\n", " ", ""][rnd(5)]);
        }
        for streaming in [false, true] {
            let mut doc = if streaming { MarkdownDoc::streaming("") } else { MarkdownDoc::parse("") };
            let (mut prev, mut at) = (0, 0);
            while at < text.len() {
                at = (at + 1 + rnd(4)).min(text.len());
                while !text.is_char_boundary(at) {
                    at += 1;
                }
                doc.append(&text[prev..at]);
                prev = at;
                let fresh = if streaming { MarkdownDoc::streaming(&text[..at]) } else { MarkdownDoc::parse(&text[..at]) };
                same_blocks(doc.blocks(), fresh.blocks(), &format!("case {case}, streaming {streaming}: {:?}", &text[..at]));
            }
        }
    }
}
