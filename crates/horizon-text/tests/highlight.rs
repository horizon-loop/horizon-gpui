//! Highlighting: tokens per language on fixtures (web languages checked against the web tokenizer's own output,
//! `fixtures/gen-expected.mjs`), round-trip, and incremental re-highlighting equal to a full highlight.

use horizon_text::{DiffKind, HighlightedLine, Highlighter, Language, SyntaxKind, highlight};
use serde_json::Value;

const FIXTURES: &[(&str, Language)] = &[
    ("kotlin.kt", Language::Kotlin),
    ("typescript.ts", Language::TypeScript),
    ("tsx.tsx", Language::Tsx),
    ("javascript.js", Language::JavaScript),
    ("python.py", Language::Python),
    ("go.go", Language::Go),
    ("rust.rs", Language::Rust),
    ("json.json", Language::Json),
    ("bash.sh", Language::Bash),
    ("diff.diff", Language::Diff),
];

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn tokens(line: &HighlightedLine) -> Vec<(String, String)> {
    line.tokens().map(|(text, kind)| (kind.name().to_owned(), text.to_owned())).collect()
}

fn assert_tiles(lines: &[HighlightedLine], code: &str) {
    let joined: Vec<&str> = lines.iter().map(|l| &*l.text).collect();
    assert_eq!(joined.join("\n"), code, "lines round-trip");
    for line in lines {
        let mut at = 0;
        for span in &line.spans {
            assert_eq!(span.start as usize, at, "spans tile {:?}", line.text);
            assert!(span.end > span.start, "no empty spans");
            at = span.end as usize;
        }
        assert_eq!(at, line.text.len(), "spans cover {:?}", line.text);
    }
}

#[test]
fn web_languages_match_the_web_tokenizer() {
    for (file, language) in FIXTURES {
        let code = fixture(file);
        let stem = file.split('.').next().unwrap();
        let expected: Value = serde_json::from_str(&fixture(&format!("{stem}.expected.json"))).unwrap();
        assert_eq!(expected["language"], language.name());
        let lines = highlight(&code, *language);
        assert_tiles(&lines, &code);
        let expected = expected["lines"].as_array().unwrap();
        assert_eq!(lines.len(), expected.len(), "{file}: line count");
        for (ix, (line, want)) in lines.iter().zip(expected).enumerate() {
            let want_tokens: Vec<(String, String)> = want["tokens"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| (t[0].as_str().unwrap().to_owned(), t[1].as_str().unwrap().to_owned()))
                .collect();
            assert_eq!(tokens(line), want_tokens, "{file}:{}: {:?}", ix + 1, line.text);
            let want_diff = match want.get("diff").and_then(Value::as_str) {
                Some("add") => Some(DiffKind::Added),
                Some("remove") => Some(DiffKind::Removed),
                _ => None,
            };
            assert_eq!(line.diff, want_diff, "{file}:{}: diff", ix + 1);
        }
    }
}

fn kinds_of(lines: &[HighlightedLine], kind: SyntaxKind) -> Vec<&str> {
    lines.iter().flat_map(|l| l.tokens()).filter(|(_, k)| *k == kind).map(|(t, _)| t).collect()
}

#[test]
fn extra_languages() {
    let toml = highlight("[package]\nname = \"horizon\" # the crate\nversion = 1\n[[bin]]\nopt = true", Language::Toml);
    assert_eq!(kinds_of(&toml, SyntaxKind::Type), ["[package]", "[[bin]]"]);
    assert_eq!(kinds_of(&toml, SyntaxKind::Field), ["name", "version", "opt"]);
    assert_eq!(kinds_of(&toml, SyntaxKind::String), ["\"horizon\""]);
    assert_eq!(kinds_of(&toml, SyntaxKind::Comment), ["# the crate"]);
    assert_eq!(kinds_of(&toml, SyntaxKind::Constant), ["true"]);

    let yaml = highlight("on:\n  push:\n    - branches: [main] # ci\nurl: http://a/b#c\nok: true", Language::Yaml);
    assert_eq!(kinds_of(&yaml, SyntaxKind::Field), ["on", "push", "branches", "url", "ok"]);
    assert_eq!(kinds_of(&yaml, SyntaxKind::Comment), ["# ci"]);

    let css = highlight(".card:hover { color: #fff; margin: 4px; } /* c */\n@media (min-width: 640px) {}", Language::Css);
    assert_eq!(kinds_of(&css, SyntaxKind::Number), ["#fff", "4", "640"]);
    assert_eq!(kinds_of(&css, SyntaxKind::Field), ["card", "color", "margin", "min-width"]);
    assert_eq!(kinds_of(&css, SyntaxKind::Annotation), ["@media"]);
    assert_eq!(kinds_of(&css, SyntaxKind::Comment), ["/* c */"]);

    let html = highlight("<div class=\"card\"><!-- note -->\n<a href='x'>Hi</a></div>", Language::Html);
    assert_eq!(kinds_of(&html, SyntaxKind::Tag), ["<div", "<a", "</a", "</div"]);
    assert_eq!(kinds_of(&html, SyntaxKind::Field), ["class", "href"]);
    assert_eq!(kinds_of(&html, SyntaxKind::Comment), ["<!-- note -->"]);

    let sql = highlight("SELECT id, count(*) FROM invoices -- all\nWHERE total > 10 AND name = 'x';", Language::Sql);
    assert_eq!(kinds_of(&sql, SyntaxKind::Keyword), ["SELECT", "FROM", "WHERE", "AND"]);
    assert_eq!(kinds_of(&sql, SyntaxKind::Function), ["count"]);
    assert_eq!(kinds_of(&sql, SyntaxKind::Comment), ["-- all"]);

    let swift = highlight("/// Doc\n@MainActor struct Rate { let value: Double = 1.5 }\nguard let x else { return nil }", Language::Swift);
    assert_eq!(kinds_of(&swift, SyntaxKind::Doc), ["/// Doc"]);
    assert_eq!(kinds_of(&swift, SyntaxKind::Annotation), ["@MainActor"]);
    assert_eq!(kinds_of(&swift, SyntaxKind::Keyword), ["struct", "let", "guard", "let", "else", "return"]);
    assert_eq!(kinds_of(&swift, SyntaxKind::Constant), ["nil"]);

    let md = highlight("# Title\nSee [docs](https://x.y) and `code`.\n```kotlin\nval x = 1\n```\n- item\n> quote", Language::Markdown);
    assert_eq!(kinds_of(&md, SyntaxKind::Keyword), ["# Title"]);
    assert_eq!(kinds_of(&md, SyntaxKind::Function), ["[docs]"]);
    assert_eq!(kinds_of(&md, SyntaxKind::String), ["(https://x.y)", "`code`", "```kotlin", "val x = 1", "```"]);
    assert_eq!(kinds_of(&md, SyntaxKind::Operator), ["-", ">"]);

    for (code, language) in [
        ("a = 1\n\"\"\"\nmulti\n\"\"\"", Language::Toml),
        ("k: v\n# c", Language::Yaml),
        ("a{}/*\n*/", Language::Css),
        ("<p>\n<!--\n-->", Language::Html),
        ("/* a\n b */ select", Language::Sql),
        ("\"\"\"\nx\n\"\"\"", Language::Swift),
        ("```\n# not a heading\n```\n# heading", Language::Markdown),
        ("> > - quoted item\n  12. twelve [a](b) `c` | d\n- `x` → [y](z)", Language::Markdown),
    ] {
        assert_tiles(&highlight(code, language), code);
    }
}

#[test]
fn markdown_inline_edge_cases_and_long_lines() {
    // A link label holds no brackets and its target needs a `)`; a backtick run closes with the next run as long.
    let md = highlight("[a [b](c) x](y) [z](w", Language::Markdown);
    assert_eq!(kinds_of(&md, SyntaxKind::Function), ["[b]"]);
    assert_eq!(kinds_of(&md, SyntaxKind::String), ["(c)"]);
    let md = highlight("x ``` a `` b ` c `` d", Language::Markdown);
    assert_eq!(kinds_of(&md, SyntaxKind::String), ["`` b ` c ``"]);

    // Inline syntax is scanned in a line's first 4 KB; the rest is one plain span, so a line's work is bounded.
    let long = "[x](y) `z` ".repeat(10_000);
    let md = highlight(&long, Language::Markdown);
    assert_tiles(&md, &long);
    let spans = &md[0].spans;
    let last = spans.last().unwrap();
    assert_eq!((last.kind, last.end as usize), (SyntaxKind::Plain, long.len()));
    assert!(last.start <= 4096, "{}", last.start);
    assert!(spans.len() <= 4096 / 11 * 5 + 5, "{} spans", spans.len());
    // Lines that made every `[` or backtick run search to the end of the line (quadratic) highlight as plain.
    let ticks = format!("x {}", (1..=1400).rev().map(|n| "`".repeat(n)).collect::<Vec<_>>().join(" "));
    for line in ["[](".repeat(300_000), "[".repeat(1 << 20), ticks] {
        let md = highlight(&line, Language::Markdown);
        assert_tiles(&md, &line);
        assert!(md[0].spans.iter().all(|s| s.kind == SyntaxKind::Plain), "no link or code span");
    }
}

#[test]
fn every_language_tiles_every_fixture() {
    for (file, _) in FIXTURES {
        let code = fixture(file);
        for language in Language::ALL {
            assert_tiles(&highlight(&code, language), &code);
        }
    }
}

#[test]
fn multi_line_constructs_carry_state() {
    let md = highlight("```\n# not a heading\n```\n# heading", Language::Markdown);
    assert_eq!(md[1].spans[0].kind, SyntaxKind::String);
    assert_eq!(md[3].spans[0].kind, SyntaxKind::Keyword);
    let py = highlight("x = \"\"\"\ndef not_code():\n\"\"\"\ndef code(): pass", Language::Python);
    assert!(py[1].tokens().all(|(_, k)| k == SyntaxKind::String));
    assert!(py[3].tokens().any(|(t, k)| t == "def" && k == SyntaxKind::Keyword));
}

#[test]
fn language_names_and_paths() {
    for language in Language::ALL {
        assert_eq!(Language::from_name(language.name()), Some(language));
    }
    assert_eq!(Language::from_fence("kt"), Language::Kotlin);
    assert_eq!(Language::from_fence("TSX title=\"a\""), Language::Tsx);
    assert_eq!(Language::from_fence("sh"), Language::Bash);
    assert_eq!(Language::from_fence("brainfuck"), Language::Plain);
    assert_eq!(Language::from_path("src/billing/RateTable.kt"), Language::Kotlin);
    assert_eq!(Language::from_path("Cargo.toml"), Language::Toml);
    assert_eq!(Language::from_path("README"), Language::Plain);
}

/// Edits applied through [`Highlighter`] give the same lines as highlighting the edited text from scratch, and
/// re-highlight only up to where the line state converges.
#[test]
fn incremental_edits_equal_full_highlight() {
    // Each fixture in its language, and three fixtures in every language (other languages' syntax exercises the
    // extra grammars' multi-line states: markdown fences, toml triple strings, html comments, ...).
    let cases = FIXTURES.iter().copied().chain(
        ["kotlin.kt", "python.py", "tsx.tsx"].into_iter().flat_map(|file| Language::ALL.map(|language| (file, language))),
    );
    for (file, language) in cases {
        let language = &language;
        let code = fixture(file);
        let base: Vec<&str> = code.split('\n').collect();
        for ix in 0..base.len() {
            let original = base[ix];
            // Insert a character, open a block comment, open a string, delete the line, split it.
            let mid = original.char_indices().nth(original.chars().count() / 2).map_or(original.len(), |(i, _)| i);
            let edits: [Vec<String>; 5] = [
                vec![format!("{}x{}", &original[..mid], &original[mid..])],
                vec![format!("{original} /*")],
                vec![format!("\"{original}")],
                vec![],
                vec![original[..mid].to_owned(), original[mid..].to_owned()],
            ];
            for edit in edits {
                let mut highlighter = Highlighter::new(&code, *language);
                let touched = highlighter.splice(ix..ix + 1, edit.iter().map(String::as_str));
                let mut lines = base.clone();
                lines.splice(ix..ix + 1, edit.iter().map(String::as_str));
                let edited = lines.join("\n");
                let full = highlight(&edited, *language);
                assert_eq!(highlighter.lines(), &full[..], "{file}:{} edit {edit:?}", ix + 1);
                assert_eq!(highlighter.text(), edited);
                assert!(touched.start == ix, "re-highlight starts at the edit");
            }
        }
    }
}

#[test]
fn single_line_edit_rehighlights_one_line() {
    let code = fixture("kotlin.kt");
    let mut highlighter = Highlighter::new(&code, Language::Kotlin);
    let before = highlighter.lines().to_vec();
    let touched = highlighter.set_line(18, "fun post(invoice: Invoice, dryRun: Boolean): Receipt {");
    assert_eq!(touched, 18..19);
    for (ix, (a, b)) in before.iter().zip(highlighter.lines()).enumerate() {
        if ix != 18 {
            assert!(std::sync::Arc::ptr_eq(&a.text, &b.text), "line {ix} untouched");
        }
    }
    // Opening a block comment re-highlights until a `*/` closes it (the doc comment's end, line 7).
    let touched = highlighter.set_line(2, "/* open");
    assert_eq!(touched, 2..7);
    let touched = highlighter.set_line(2, "import java.math.BigDecimal");
    assert_eq!(touched, 2..7);
    assert_eq!(highlighter.lines(), &highlight(&highlighter.text(), Language::Kotlin)[..]);
}

#[test]
fn pathological_input_stays_linear() {
    let quotes = "\"\\".repeat(50_000);
    let start = std::time::Instant::now();
    for language in Language::ALL {
        assert_tiles(&highlight(&quotes, language), &quotes);
    }
    assert!(start.elapsed().as_secs_f32() < 2., "linear on a line of escaped quotes");
}
