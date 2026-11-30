//! Syntax highlighting: a small, original, line-incremental tokenizer.
//!
//! A Rust port of the web library's `src/lib/highlight.ts` (same languages, same token classes, same output on the
//! web's languages, checked by `tests/highlight.rs` against the web tokenizer itself), plus toml, yaml, markdown,
//! css, html, sql and swift. It is a classifier, not a parser: comments, strings, numbers, annotations, tags and
//! words are recognised lexically; words become keywords, constants, types, functions or fields by table lookups and
//! their neighbours. Every byte of the input lands in exactly one line and the spans of a line tile it, so the text
//! always round-trips.
//!
//! Multi-line constructs (block comments, triple-quoted and template strings, markdown fences) carry a small
//! [`LineState`] from one line to the next, so [`Highlighter`] re-highlights an edited line and continues only
//! while the state at a line end differs from before (usually one line). Why not tree-sitter or syntect: see the
//! crate README (numbers).
//!
//! This module depends on `std` only (the engine benchmark includes it standalone).

use std::collections::HashSet;
use std::ops::Range;
use std::sync::{Arc, LazyLock};

/// What a span of code is. Coloured through the theme's `syn-*` tokens (`crate::syntax_color`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SyntaxKind {
    #[default]
    Plain,
    Keyword,
    String,
    Number,
    Comment,
    Doc,
    Function,
    Type,
    Constant,
    Field,
    Annotation,
    Operator,
    Tag,
}

impl SyntaxKind {
    pub const ALL: [SyntaxKind; 13] = [
        SyntaxKind::Plain,
        SyntaxKind::Keyword,
        SyntaxKind::String,
        SyntaxKind::Number,
        SyntaxKind::Comment,
        SyntaxKind::Doc,
        SyntaxKind::Function,
        SyntaxKind::Type,
        SyntaxKind::Constant,
        SyntaxKind::Field,
        SyntaxKind::Annotation,
        SyntaxKind::Operator,
        SyntaxKind::Tag,
    ];

    /// The web name (`"keyword"`, ...), as in `highlight.ts`.
    pub fn name(self) -> &'static str {
        match self {
            SyntaxKind::Plain => "plain",
            SyntaxKind::Keyword => "keyword",
            SyntaxKind::String => "string",
            SyntaxKind::Number => "number",
            SyntaxKind::Comment => "comment",
            SyntaxKind::Doc => "doc",
            SyntaxKind::Function => "function",
            SyntaxKind::Type => "type",
            SyntaxKind::Constant => "constant",
            SyntaxKind::Field => "field",
            SyntaxKind::Annotation => "annotation",
            SyntaxKind::Operator => "operator",
            SyntaxKind::Tag => "tag",
        }
    }
}

/// A highlightable language. The first eleven are the web's `Language`; the rest are extras.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Language {
    Kotlin,
    TypeScript,
    Tsx,
    JavaScript,
    Python,
    Go,
    Rust,
    Json,
    Bash,
    Diff,
    #[default]
    Plain,
    Toml,
    Yaml,
    Markdown,
    Css,
    Html,
    Sql,
    Swift,
}

impl Language {
    pub const ALL: [Language; 18] = [
        Language::Kotlin,
        Language::TypeScript,
        Language::Tsx,
        Language::JavaScript,
        Language::Python,
        Language::Go,
        Language::Rust,
        Language::Json,
        Language::Bash,
        Language::Diff,
        Language::Plain,
        Language::Toml,
        Language::Yaml,
        Language::Markdown,
        Language::Css,
        Language::Html,
        Language::Sql,
        Language::Swift,
    ];

    /// The canonical name (`"kotlin"`, `"typescript"`, ...), the web's `Language` string for the web languages.
    pub fn name(self) -> &'static str {
        match self {
            Language::Kotlin => "kotlin",
            Language::TypeScript => "typescript",
            Language::Tsx => "tsx",
            Language::JavaScript => "javascript",
            Language::Python => "python",
            Language::Go => "go",
            Language::Rust => "rust",
            Language::Json => "json",
            Language::Bash => "bash",
            Language::Diff => "diff",
            Language::Plain => "plain",
            Language::Toml => "toml",
            Language::Yaml => "yaml",
            Language::Markdown => "markdown",
            Language::Css => "css",
            Language::Html => "html",
            Language::Sql => "sql",
            Language::Swift => "swift",
        }
    }

    /// A language name or alias, case-insensitive: the canonical names plus the web's Markdown aliases (`kt`, `ts`,
    /// `js`, `py`, `sh`, `shell`, `zsh`, `rs`, `jsx`) and common file-extension names. `None` if unknown.
    pub fn from_name(name: &str) -> Option<Language> {
        let name = name.trim().to_ascii_lowercase();
        Some(match name.as_str() {
            "kotlin" | "kt" | "kts" => Language::Kotlin,
            "typescript" | "ts" | "mts" | "cts" => Language::TypeScript,
            "tsx" | "jsx" => Language::Tsx,
            "javascript" | "js" | "mjs" | "cjs" => Language::JavaScript,
            "python" | "py" | "pyi" => Language::Python,
            "go" | "golang" => Language::Go,
            "rust" | "rs" => Language::Rust,
            "json" | "jsonc" | "json5" => Language::Json,
            "bash" | "sh" | "shell" | "zsh" | "console" => Language::Bash,
            "diff" | "patch" => Language::Diff,
            "plain" | "text" | "txt" | "plaintext" => Language::Plain,
            "toml" => Language::Toml,
            "yaml" | "yml" => Language::Yaml,
            "markdown" | "md" => Language::Markdown,
            "css" | "scss" | "less" => Language::Css,
            "html" | "htm" | "xml" | "svg" | "vue" => Language::Html,
            "sql" => Language::Sql,
            "swift" => Language::Swift,
            _ => return None,
        })
    }

    /// A fenced code block's info string (```` ```kotlin title="x" ````): its first word, else [`Language::Plain`].
    pub fn from_fence(info: &str) -> Language {
        info.split(|c: char| c.is_whitespace() || c == ',' || c == '{').next().and_then(Language::from_name).unwrap_or_default()
    }

    /// By file name or path extension (`RateTable.kt` → Kotlin), else [`Language::Plain`].
    pub fn from_path(path: &str) -> Language {
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        match file {
            "Dockerfile" | "Makefile" | ".bashrc" | ".zshrc" | ".profile" => return Language::Bash,
            "Cargo.lock" => return Language::Toml,
            _ => {}
        }
        file.rsplit_once('.').and_then(|(_, ext)| Language::from_name(ext)).unwrap_or_default()
    }
}

/// A classified byte range of one line. Spans of a line are sorted, contiguous and cover the whole line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: u32,
    pub end: u32,
    pub kind: SyntaxKind,
}

impl Span {
    pub fn range(&self) -> Range<usize> {
        self.start as usize..self.end as usize
    }

    pub fn len(&self) -> usize {
        (self.end - self.start) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// A diff line's role (web `CodeLine.diff`): `+` lines are added, `-` lines removed (`+++`/`---` headers are neither).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffKind {
    Added,
    Removed,
}

/// One line of highlighted code: its text (no newline) and the spans that tile it. Adjacent plain runs are merged;
/// an empty line has no spans.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HighlightedLine {
    pub text: Arc<str>,
    pub spans: Vec<Span>,
    pub diff: Option<DiffKind>,
}

impl HighlightedLine {
    /// `(text, kind)` per span.
    pub fn tokens(&self) -> impl Iterator<Item = (&str, SyntaxKind)> + '_ {
        self.spans.iter().map(|span| (&self.text[span.range()], span.kind))
    }
}

/// Highlights `code` into lines (split at `\n`; `"a\n"` is two lines, the second empty). Joining the lines' text with
/// `\n` gives back `code` exactly.
pub fn highlight(code: &str, language: Language) -> Vec<HighlightedLine> {
    let mut state = LineState::default();
    code.split('\n')
        .map(|text| {
            let (line, next) = highlight_line(text, language, state);
            state = next;
            line
        })
        .collect()
}

/// The tokenizer's state between lines: which multi-line construct (if any) is open, and whether the last
/// non-space token ended with `.` (a following word is a field). Opaque; compared to stop re-highlighting early.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LineState {
    mode: Mode,
    prev_dot: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Mode {
    #[default]
    Normal,
    /// Inside a block comment (`doc`: a `/**` doc comment) ended by the grammar's block-comment closer.
    Block { doc: bool },
    /// Inside a triple-quoted string of this quote byte.
    Triple(u8),
    /// Inside a backtick string.
    Backtick,
    /// Markdown: inside a fenced code block opened by this many backticks / tildes.
    Fence { tick: u8, len: u8 },
}

/// Highlights one line that starts in `state`; returns the line and the state at its end.
pub fn highlight_line(text: &str, language: Language, state: LineState) -> (HighlightedLine, LineState) {
    let mut spans = Vec::new();
    let mut diff = None;
    let state = match language {
        Language::Plain => {
            push(&mut spans, 0, text.len(), SyntaxKind::Plain);
            state
        }
        Language::Diff => {
            let kind = if text.starts_with("@@") { SyntaxKind::Keyword } else { SyntaxKind::Plain };
            push(&mut spans, 0, text.len(), kind);
            if text.starts_with('+') && !text.starts_with("+++") {
                diff = Some(DiffKind::Added);
            } else if text.starts_with('-') && !text.starts_with("---") {
                diff = Some(DiffKind::Removed);
            }
            state
        }
        Language::Markdown => markdown_line(text, state, &mut spans),
        _ => Scanner { text, b: text.as_bytes(), g: grammar(language), spans: &mut spans, prev_dot: state.prev_dot }
            .run(state.mode),
    };
    (HighlightedLine { text: Arc::from(text), spans, diff }, state)
}

/// Appends a span, merging adjacent plain runs (web `tokenize`: "merge runs of plain text into one token").
fn push(spans: &mut Vec<Span>, start: usize, end: usize, kind: SyntaxKind) {
    if start == end {
        return;
    }
    if kind == SyntaxKind::Plain
        && let Some(last) = spans.last_mut()
        && last.kind == SyntaxKind::Plain
        && last.end as usize == start
    {
        last.end = end as u32;
        return;
    }
    spans.push(Span { start: start as u32, end: end as u32, kind });
}

/// An editable highlighted document: lines plus the [`LineState`] at each line end, so an edit re-highlights from
/// the edited line until the state converges (one line unless the edit opens or closes a multi-line construct).
#[derive(Clone, Debug)]
pub struct Highlighter {
    language: Language,
    lines: Vec<HighlightedLine>,
    /// `ends[i]`: the state at the end of line `i`.
    ends: Vec<LineState>,
}

impl Highlighter {
    pub fn new(code: &str, language: Language) -> Self {
        let mut this = Highlighter { language, lines: Vec::new(), ends: Vec::new() };
        this.set_text(code);
        this
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn lines(&self) -> &[HighlightedLine] {
        &self.lines
    }

    pub fn into_lines(self) -> Vec<HighlightedLine> {
        self.lines
    }

    /// Replaces everything and highlights it in full.
    pub fn set_text(&mut self, code: &str) {
        self.lines.clear();
        self.ends.clear();
        let mut state = LineState::default();
        for text in code.split('\n') {
            let (line, next) = highlight_line(text, self.language, state);
            self.lines.push(line);
            self.ends.push(next);
            state = next;
        }
    }

    /// Switches language and re-highlights.
    pub fn set_language(&mut self, language: Language) {
        if language != self.language {
            self.language = language;
            let code = self.text();
            self.set_text(&code);
        }
    }

    /// The document text (lines joined with `\n`).
    pub fn text(&self) -> String {
        let mut out = String::with_capacity(self.lines.iter().map(|l| l.text.len() + 1).sum());
        for (i, line) in self.lines.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&line.text);
        }
        out
    }

    /// Replaces line `ix`; returns the lines re-highlighted.
    pub fn set_line(&mut self, ix: usize, text: &str) -> Range<usize> {
        self.splice(ix..ix + 1, [text])
    }

    /// Replaces lines `range` with `new_lines` (each without `\n`) and re-highlights from `range.start` until the
    /// line-end state matches the old one. Returns the range of lines (new numbering) that were re-highlighted;
    /// lines outside it are unchanged (same spans, same `Arc` text). Panics if `range` is out of bounds.
    pub fn splice<'a>(&mut self, range: Range<usize>, new_lines: impl IntoIterator<Item = &'a str>) -> Range<usize> {
        let start = range.start;
        // The old start state of the first line after the range: the old end state of the range's last line.
        let old_after = if range.end > 0 { self.ends[range.end - 1] } else { LineState::default() };
        let texts: Vec<&str> = new_lines.into_iter().collect();
        let inserted = texts.len();
        let placeholder = HighlightedLine { text: Arc::from(""), spans: Vec::new(), diff: None };
        self.lines.splice(range.clone(), texts.iter().map(|_| placeholder.clone()));
        self.ends.splice(range, texts.iter().map(|_| LineState::default()));

        let mut state = if start > 0 { self.ends[start - 1] } else { LineState::default() };
        if inserted == 0 && state == old_after {
            return start..start;
        }
        let mut ix = start;
        while ix < self.lines.len() {
            let text = if ix < start + inserted { texts[ix - start].to_owned() } else { self.lines[ix].text.to_string() };
            let (line, next) = highlight_line(&text, self.language, state);
            let old_end = if ix + 1 == start + inserted { old_after } else { self.ends[ix] };
            self.lines[ix] = line;
            self.ends[ix] = next;
            state = next;
            ix += 1;
            if ix >= start + inserted && next == old_end {
                break;
            }
        }
        start..ix
    }
}

// --- grammars ----------------------------------------------------------------------------------------------------

/// A string form, tried in grammar order at a quote byte.
#[derive(Clone, Copy)]
enum Str {
    /// `"""…"""` / `'''…'''`: may span lines.
    Triple(u8),
    /// `"…"` with backslash escapes, one line.
    Dq,
    /// `'…'`, one line.
    Sq,
    /// `` `…` ``: may span lines.
    Bt,
    /// Go rune `'x'`: at least one character.
    Rune,
}

#[derive(Clone, Copy, PartialEq)]
enum Annotation {
    None,
    /// `@name.path` (Kotlin, TypeScript, Python, Swift; CSS at-rules).
    At,
    /// `#[attr]` / `#![attr]` on one line (Rust).
    RustAttr,
}

struct Grammar {
    keywords: HashSet<&'static str>,
    constants: HashSet<&'static str>,
    /// Keywords and constants match case-insensitively (SQL).
    fold_case: bool,
    /// Line doc comment prefix (Rust and Swift `///`).
    line_doc: Option<&'static str>,
    /// `/**` opens a doc block comment.
    block_doc: bool,
    line_comments: &'static [&'static str],
    /// A `#` comment starts only at the start of a word (bash, yaml): `$#`, `${#x}` and `a#b` are not comments.
    hash_word_start: bool,
    block_comment: Option<(&'static str, &'static str)>,
    strings: &'static [Str],
    annotation: Annotation,
    /// JSX / HTML tags `<Name`, `</name`.
    tag: bool,
    /// `$name`, `${…}`, `$#` (bash): constants.
    variable: bool,
    /// A string followed by `:` is a field (JSON keys).
    json_keys: bool,
    /// A bare key at the line start followed by `=` (toml) or `: ` (yaml) is a field; `[table]` lines are types.
    keys: Option<u8>,
    /// Words may contain `-` (CSS idents); `#abc` hex colours are numbers.
    css: bool,
    /// Words are plain unless keywords; a word before `=` is a field (HTML attributes).
    markup: bool,
}

impl Grammar {
    fn new(keywords: &[&'static str], constants: &[&'static str]) -> Self {
        Grammar {
            keywords: keywords.iter().copied().collect(),
            constants: constants.iter().copied().collect(),
            fold_case: false,
            line_doc: None,
            block_doc: false,
            line_comments: &[],
            hash_word_start: false,
            block_comment: None,
            strings: &[],
            annotation: Annotation::None,
            tag: false,
            variable: false,
            json_keys: false,
            keys: None,
            css: false,
            markup: false,
        }
    }

    fn c_like(mut self) -> Self {
        self.block_doc = true;
        self.line_comments = &["//"];
        self.block_comment = Some(("/*", "*/"));
        self
    }
}

const TS_KEYWORDS: &[&str] = &[
    "import", "export", "from", "default", "const", "let", "var", "function", "return", "if", "else", "for", "while",
    "do", "switch", "case", "break", "continue", "new", "class", "extends", "implements", "interface", "type", "enum",
    "async", "await", "try", "catch", "finally", "throw", "typeof", "instanceof", "in", "of", "as", "public",
    "private", "protected", "readonly", "static", "abstract", "declare", "namespace", "void", "yield",
];
const JS_CONSTANTS: &[&str] = &["true", "false", "null", "undefined", "this", "super", "NaN", "Infinity"];

static KOTLIN: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    strings: &[Str::Triple(b'"'), Str::Dq, Str::Sq],
    annotation: Annotation::At,
    ..Grammar::new(
        &[
            "package", "import", "class", "interface", "object", "fun", "val", "var", "if", "else", "when", "for",
            "while", "do", "return", "break", "continue", "is", "in", "as", "try", "catch", "finally", "throw",
            "private", "public", "protected", "internal", "override", "open", "abstract", "sealed", "data", "enum",
            "companion", "const", "suspend", "inline", "init", "constructor", "typealias", "by", "where", "lateinit",
        ],
        &["true", "false", "null", "this", "super", "it"],
    )
    .c_like()
});

static TYPESCRIPT: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    strings: &[Str::Dq, Str::Sq, Str::Bt],
    annotation: Annotation::At,
    ..Grammar::new(TS_KEYWORDS, JS_CONSTANTS).c_like()
});

static TSX: LazyLock<Grammar> = LazyLock::new(|| Grammar { strings: &[Str::Dq, Str::Sq, Str::Bt], tag: true, ..Grammar::new(TS_KEYWORDS, JS_CONSTANTS).c_like() });

static JAVASCRIPT: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    strings: &[Str::Dq, Str::Sq, Str::Bt],
    ..Grammar::new(
        &[
            "import", "export", "from", "default", "const", "let", "var", "function", "return", "if", "else", "for",
            "while", "do", "switch", "case", "break", "continue", "new", "class", "extends", "async", "await", "try",
            "catch", "finally", "throw", "typeof", "instanceof", "in", "of", "static", "yield", "void", "delete",
        ],
        JS_CONSTANTS,
    )
    .c_like()
});

static PYTHON: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    line_comments: &["#"],
    strings: &[Str::Triple(b'"'), Str::Triple(b'\''), Str::Dq, Str::Sq],
    annotation: Annotation::At,
    ..Grammar::new(
        &[
            "def", "class", "return", "if", "elif", "else", "for", "while", "in", "not", "and", "or", "is", "import",
            "from", "as", "with", "try", "except", "finally", "raise", "pass", "break", "continue", "lambda", "yield",
            "async", "await", "global", "nonlocal", "del", "assert",
        ],
        &["True", "False", "None", "self", "cls"],
    )
});

static GO: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    strings: &[Str::Dq, Str::Bt, Str::Rune],
    ..Grammar::new(
        &[
            "package", "import", "func", "return", "if", "else", "for", "range", "switch", "case", "default", "break",
            "continue", "go", "defer", "select", "chan", "map", "struct", "interface", "type", "var", "const",
            "fallthrough", "goto",
        ],
        &["true", "false", "nil", "iota"],
    )
    .c_like()
});

static RUST: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    line_doc: Some("///"),
    strings: &[Str::Dq],
    annotation: Annotation::RustAttr,
    ..Grammar::new(
        &[
            "fn", "let", "mut", "const", "static", "struct", "enum", "impl", "trait", "pub", "use", "mod", "crate",
            "super", "match", "if", "else", "for", "while", "loop", "return", "break", "continue", "as", "in", "ref",
            "move", "async", "await", "unsafe", "where", "type", "dyn",
        ],
        &["true", "false", "None", "Some", "Ok", "Err", "self", "Self"],
    )
    .c_like()
});

static JSON: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    line_comments: &["//"],
    strings: &[Str::Dq],
    json_keys: true,
    ..Grammar::new(&[], &["true", "false", "null"])
});

static BASH: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    line_comments: &["#"],
    hash_word_start: true,
    strings: &[Str::Dq, Str::Sq],
    variable: true,
    ..Grammar::new(
        &[
            "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac", "in",
            "function", "return", "exit", "export", "local", "source", "echo", "cd", "set", "unset",
        ],
        &[],
    )
});

static TOML: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    line_comments: &["#"],
    strings: &[Str::Triple(b'"'), Str::Triple(b'\''), Str::Dq, Str::Sq],
    keys: Some(b'='),
    ..Grammar::new(&[], &["true", "false", "inf", "nan"])
});

static YAML: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    line_comments: &["#"],
    hash_word_start: true,
    strings: &[Str::Dq, Str::Sq],
    keys: Some(b':'),
    ..Grammar::new(&[], &["true", "false", "null", "yes", "no", "on", "off", "True", "False", "Null", "TRUE", "FALSE"])
});

static CSS: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    block_comment: Some(("/*", "*/")),
    strings: &[Str::Dq, Str::Sq],
    annotation: Annotation::At,
    css: true,
    ..Grammar::new(
        &["important", "from", "to", "and", "not", "only", "or"],
        &["inherit", "initial", "unset", "revert", "auto", "none", "transparent", "currentColor"],
    )
});

static HTML: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    block_comment: Some(("<!--", "-->")),
    strings: &[Str::Dq, Str::Sq],
    tag: true,
    markup: true,
    ..Grammar::new(&[], &[])
});

static SQL: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    fold_case: true,
    line_comments: &["--"],
    block_comment: Some(("/*", "*/")),
    strings: &[Str::Sq, Str::Dq],
    ..Grammar::new(
        &[
            "select", "from", "where", "and", "or", "not", "in", "is", "as", "on", "join", "inner", "left", "right",
            "outer", "full", "cross", "group", "by", "order", "having", "limit", "offset", "insert", "into", "values",
            "update", "set", "delete", "create", "alter", "drop", "table", "index", "view", "primary", "key",
            "foreign", "references", "unique", "default", "check", "constraint", "distinct", "union", "all",
            "exists", "between", "like", "case", "when", "then", "else", "end", "with", "returning", "asc", "desc",
            "begin", "commit", "rollback", "transaction", "if", "cascade", "using", "over", "partition",
        ],
        &["null", "true", "false"],
    )
});

static SWIFT: LazyLock<Grammar> = LazyLock::new(|| Grammar {
    line_doc: Some("///"),
    strings: &[Str::Triple(b'"'), Str::Dq],
    annotation: Annotation::At,
    ..Grammar::new(
        &[
            "import", "class", "struct", "enum", "protocol", "extension", "func", "var", "let", "if", "else", "guard",
            "switch", "case", "default", "for", "while", "repeat", "return", "break", "continue", "in", "where",
            "throw", "throws", "rethrows", "try", "catch", "do", "public", "private", "fileprivate", "internal",
            "open", "static", "final", "override", "mutating", "init", "deinit", "async", "await", "some", "any",
            "typealias", "associatedtype", "inout", "is", "as", "defer", "weak", "lazy", "actor", "subscript",
        ],
        &["true", "false", "nil", "self", "Self", "super"],
    )
    .c_like()
});

fn grammar(language: Language) -> &'static Grammar {
    match language {
        Language::Kotlin => &KOTLIN,
        Language::TypeScript => &TYPESCRIPT,
        Language::Tsx => &TSX,
        Language::JavaScript => &JAVASCRIPT,
        Language::Python => &PYTHON,
        Language::Go => &GO,
        Language::Rust => &RUST,
        Language::Json => &JSON,
        Language::Bash => &BASH,
        Language::Toml => &TOML,
        Language::Yaml => &YAML,
        Language::Css => &CSS,
        Language::Html => &HTML,
        Language::Sql => &SQL,
        Language::Swift => &SWIFT,
        Language::Diff | Language::Plain | Language::Markdown => unreachable!("handled by highlight_line"),
    }
}

// --- the scanner -------------------------------------------------------------------------------------------------

fn is_word_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b'$'
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

/// JS `\w` (ASCII): the `\b` before numbers.
fn is_regex_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_op(b: u8) -> bool {
    matches!(b, b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'<' | b'>' | b'!' | b'&' | b'|' | b'^' | b'~' | b'?' | b':')
}

struct Scanner<'a, 's> {
    text: &'a str,
    b: &'a [u8],
    g: &'static Grammar,
    spans: &'s mut Vec<Span>,
    prev_dot: bool,
}

/// How a one-line quoted string ended: closed at `end`, or not closed and its open form spans `..end`.
enum Quoted {
    Closed(usize),
    Open(usize),
}

impl Scanner<'_, '_> {
    fn emit(&mut self, start: usize, end: usize, kind: SyntaxKind) {
        push(self.spans, start, end, kind);
        // Web `prev`: the last character of the last non-space token.
        if end > start {
            self.prev_dot = self.b[end - 1] == b'.';
        }
    }

    fn run(mut self, mode: Mode) -> LineState {
        let len = self.b.len();
        // Finish a construct carried over from the previous line.
        let mut i = match mode {
            Mode::Normal => 0,
            Mode::Block { doc } => {
                let close = self.g.block_comment.map_or("*/", |(_, close)| close);
                let kind = if doc { SyntaxKind::Doc } else { SyntaxKind::Comment };
                match self.text.find(close) {
                    Some(at) => {
                        self.emit(0, at + close.len(), kind);
                        at + close.len()
                    }
                    None => {
                        self.emit(0, len, kind);
                        return LineState { mode, prev_dot: self.prev_dot };
                    }
                }
            }
            Mode::Triple(q) => match find_triple(self.b, 0, q) {
                Some(end) => {
                    self.emit(0, end, SyntaxKind::String);
                    end
                }
                None => {
                    self.emit(0, len, SyntaxKind::String);
                    return LineState { mode, prev_dot: self.prev_dot };
                }
            },
            Mode::Backtick => match scan_backtick(self.b, 0) {
                Some(end) => {
                    self.emit(0, end, SyntaxKind::String);
                    end
                }
                None => {
                    self.emit(0, len, SyntaxKind::String);
                    return LineState { mode, prev_dot: self.prev_dot };
                }
            },
            Mode::Fence { .. } => unreachable!("markdown only"),
        };
        if i == 0 && self.g.keys.is_some() {
            i = self.line_key(i);
        }
        while i < len {
            match self.token(i) {
                Ok(next) => i = next,
                Err(mode) => return LineState { mode, prev_dot: self.prev_dot },
            }
        }
        LineState { mode: Mode::Normal, prev_dot: self.prev_dot }
    }

    /// toml / yaml line starts: `[table]` headers (toml) and `key =` / `key:` fields.
    fn line_key(&mut self, start: usize) -> usize {
        let b = self.b;
        let mut i = start;
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        let sep = self.g.keys.unwrap_or(b'=');
        if sep == b':' && b.get(i) == Some(&b'-') && b.get(i + 1).is_none_or(|c| *c == b' ') {
            // A yaml list item: `- key: value`.
            i = (i + 2).min(b.len());
            while i < b.len() && b[i] == b' ' {
                i += 1;
            }
        }
        if sep == b'=' && b.get(i) == Some(&b'[') {
            if let Some(close) = self.text[i..].find(']') {
                self.emit(start, i, SyntaxKind::Plain);
                let mut end = i + close + 1;
                if b.get(end) == Some(&b']') {
                    end += 1;
                }
                self.emit(i, end, SyntaxKind::Type);
                return end;
            }
            return start;
        }
        let key_start = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'_' | b'-' | b'.')) {
            i += 1;
        }
        let key_end = i;
        if key_end == key_start {
            return start;
        }
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        let is_key = b.get(i) == Some(&sep) && (sep != b':' || b.get(i + 1).is_none_or(|c| *c == b' ' || *c == b'\t'));
        if !is_key {
            return start;
        }
        self.emit(start, key_start, SyntaxKind::Plain);
        self.emit(key_start, key_end, SyntaxKind::Field);
        key_end
    }

    /// Classifies the token at `i`; returns where it ends, or the mode a construct left open at the line end.
    fn token(&mut self, i: usize) -> Result<usize, Mode> {
        let (b, g, len) = (self.b, self.g, self.b.len());
        let c = b[i];
        let rest = &self.text[i..];

        // Doc comments, then comments (web order: doc alternatives first).
        if let Some(doc) = g.line_doc
            && rest.starts_with(doc)
        {
            self.emit(i, len, SyntaxKind::Doc);
            return Ok(len);
        }
        if g.block_doc && rest.starts_with("/**") {
            return self.block(i, 3, true);
        }
        for prefix in g.line_comments {
            if rest.starts_with(prefix) && (!g.hash_word_start || i == 0 || matches!(b[i - 1], b' ' | b'\t' | b'\r' | 0x0b | 0x0c | b';' | b'|' | b'&' | b'(')) {
                self.emit(i, len, SyntaxKind::Comment);
                return Ok(len);
            }
        }
        if let Some((open, _)) = g.block_comment
            && rest.starts_with(open)
        {
            return self.block(i, open.len(), false);
        }

        // Strings: the closed forms in grammar order, then the open (unclosed) forms.
        if matches!(c, b'"' | b'\'' | b'`') {
            let mut open_end = None;
            for form in g.strings {
                match *form {
                    Str::Triple(q) if c == q && rest.as_bytes().starts_with(&[q, q, q]) => {
                        return match find_triple(b, i + 3, q) {
                            Some(end) => Ok(self.string(i, end)),
                            None => {
                                self.emit(i, len, SyntaxKind::String);
                                Err(Mode::Triple(q))
                            }
                        };
                    }
                    Str::Bt if c == b'`' => {
                        return match scan_backtick(b, i + 1) {
                            Some(end) => Ok(self.string(i, end)),
                            None => {
                                self.emit(i, len, SyntaxKind::String);
                                Err(Mode::Backtick)
                            }
                        };
                    }
                    Str::Dq if c == b'"' => match scan_quoted(b, i, false) {
                        Quoted::Closed(end) => return Ok(self.string(i, end)),
                        Quoted::Open(end) => open_end = open_end.or(Some(end)),
                    },
                    Str::Sq if c == b'\'' => match scan_quoted(b, i, false) {
                        Quoted::Closed(end) => return Ok(self.string(i, end)),
                        Quoted::Open(end) => open_end = open_end.or(Some(end)),
                    },
                    Str::Rune if c == b'\'' => match scan_quoted(b, i, true) {
                        Quoted::Closed(end) => return Ok(self.string(i, end)),
                        Quoted::Open(end) => open_end = open_end.or(Some(end)),
                    },
                    _ => {}
                }
            }
            // An unclosed quote: consumed as plain text as far as the closed form scanned (web `open`).
            if let Some(end) = open_end {
                self.emit(i, end, SyntaxKind::Plain);
                return Ok(end);
            }
        }

        match g.annotation {
            Annotation::At if c == b'@' && b.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic() || *n == b'_') => {
                let mut end = i + 2;
                while end < len && (is_regex_word(b[end]) || b[end] == b'.' || (g.css && b[end] == b'-')) {
                    end += 1;
                }
                self.emit(i, end, SyntaxKind::Annotation);
                return Ok(end);
            }
            Annotation::RustAttr if c == b'#' => {
                let mut j = i + 1;
                if b.get(j) == Some(&b'!') && b.get(j + 1) == Some(&b'[') {
                    j += 1;
                }
                if b.get(j) == Some(&b'[')
                    && let Some(close) = b[j + 1..].iter().position(|&x| x == b']')
                {
                    let end = j + 1 + close + 1;
                    self.emit(i, end, SyntaxKind::Annotation);
                    return Ok(end);
                }
            }
            _ => {}
        }

        if g.tag && c == b'<' {
            let mut j = i + 1;
            if b.get(j) == Some(&b'/') {
                j += 1;
            }
            if b.get(j).is_some_and(u8::is_ascii_alphabetic) {
                let mut end = j + 1;
                while end < len && (is_regex_word(b[end]) || b[end] == b'.' || (g.markup && b[end] == b'-')) {
                    end += 1;
                }
                self.emit(i, end, SyntaxKind::Tag);
                return Ok(end);
            }
        }

        if g.variable && c == b'$' {
            let end = match b.get(i + 1) {
                Some(b'{') => b[i + 2..].iter().position(|&x| x == b'}').map(|p| i + 2 + p + 1),
                Some(n) if is_regex_word(*n) => {
                    let mut end = i + 2;
                    while end < len && is_regex_word(b[end]) {
                        end += 1;
                    }
                    Some(end)
                }
                Some(b'#' | b'?' | b'$' | b'!' | b'@' | b'*' | b'-') => Some(i + 2),
                _ => None,
            };
            if let Some(end) = end {
                self.emit(i, end, SyntaxKind::Constant);
                return Ok(end);
            }
        }

        if g.css && c == b'#' {
            let mut end = i + 1;
            while end < len && b[end].is_ascii_hexdigit() {
                end += 1;
            }
            if matches!(end - i - 1, 3 | 4 | 6 | 8) && b.get(end).is_none_or(|n| !is_regex_word(*n)) {
                self.emit(i, end, SyntaxKind::Number);
                return Ok(end);
            }
        }

        if c.is_ascii_digit() && (i == 0 || !is_regex_word(b[i - 1])) {
            let end = scan_number(b, i);
            self.emit(i, end, SyntaxKind::Number);
            return Ok(end);
        }

        if is_word_start(c) {
            let mut end = i + 1;
            while end < len && (is_word_byte(b[end]) || (g.css && b[end] == b'-')) {
                end += 1;
            }
            let kind = self.classify(&self.text[i..end], b.get(end).copied());
            self.emit(i, end, kind);
            return Ok(end);
        }

        if is_op(c) {
            let mut end = i + 1;
            // HTML: `></div` is an operator and a closing tag (TSX keeps the web's greedy run).
            while end < len && is_op(b[end]) && !(g.markup && b[end] == b'<') {
                end += 1;
            }
            self.emit(i, end, SyntaxKind::Operator);
            return Ok(end);
        }

        let ch = rest.chars().next().unwrap_or(' ');
        if ch.is_whitespace() {
            // Spaces don't update `prev` (web: `if (gr.space === undefined) prev = …`).
            let end = i + rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
            push(self.spans, i, end, SyntaxKind::Plain);
            return Ok(end);
        }
        let end = i + ch.len_utf8();
        self.emit(i, end, SyntaxKind::Plain);
        Ok(end)
    }

    fn string(&mut self, start: usize, end: usize) -> usize {
        let field = self.g.json_keys && {
            let after = &self.b[end..];
            let skip = after.iter().take_while(|c| c.is_ascii_whitespace()).count();
            after.get(skip) == Some(&b':')
        };
        self.emit(start, end, if field { SyntaxKind::Field } else { SyntaxKind::String });
        end
    }

    /// A block comment opened at `i` by `open_len` bytes.
    fn block(&mut self, i: usize, open_len: usize, doc: bool) -> Result<usize, Mode> {
        let close = self.g.block_comment.map_or("*/", |(_, close)| close);
        let kind = if doc { SyntaxKind::Doc } else { SyntaxKind::Comment };
        match self.text[i + open_len..].find(close) {
            Some(at) => {
                let end = i + open_len + at + close.len();
                self.emit(i, end, kind);
                Ok(end)
            }
            None => {
                self.emit(i, self.b.len(), kind);
                Err(Mode::Block { doc })
            }
        }
    }

    /// Web `classify`.
    fn classify(&self, word: &str, next: Option<u8>) -> SyntaxKind {
        let g = self.g;
        let (keywords, constants) = (&g.keywords, &g.constants);
        let folded;
        let key = if g.fold_case && word.bytes().any(|c| c.is_ascii_uppercase()) {
            folded = word.to_ascii_lowercase();
            folded.as_str()
        } else {
            word
        };
        if keywords.contains(key) {
            return SyntaxKind::Keyword;
        }
        if g.markup {
            return if next == Some(b'=') { SyntaxKind::Field } else { SyntaxKind::Plain };
        }
        let bytes = word.as_bytes();
        let upper_const = bytes.len() > 1
            && bytes[0].is_ascii_uppercase()
            && bytes[1..].iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_');
        if constants.contains(key) || upper_const {
            return SyntaxKind::Constant;
        }
        if bytes[0].is_ascii_uppercase() {
            return SyntaxKind::Type;
        }
        if next == Some(b'(') {
            return SyntaxKind::Function;
        }
        if self.prev_dot {
            return SyntaxKind::Field;
        }
        if g.css && next == Some(b':') {
            return SyntaxKind::Field;
        }
        SyntaxKind::Plain
    }
}

/// The end of a `"""` / `'''` closer at or after `from`.
fn find_triple(b: &[u8], from: usize, q: u8) -> Option<usize> {
    let mut i = from;
    while i + 3 <= b.len() {
        if b[i] == q && b[i + 1] == q && b[i + 2] == q {
            return Some(i + 3);
        }
        i += 1;
    }
    None
}

/// A backtick string body from `from` (after the opening backtick): the end past the closing backtick, if on this
/// line. Backslash escapes the next byte.
fn scan_backtick(b: &[u8], from: usize) -> Option<usize> {
    let mut j = from;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 2,
            b'`' => return Some(j + 1),
            _ => j += 1,
        }
    }
    None
}

/// A one-line quoted string at `i` (its quote byte opens and closes it). `rune`: needs at least one character.
fn scan_quoted(b: &[u8], i: usize, rune: bool) -> Quoted {
    let q = b[i];
    let mut j = i + 1;
    while j < b.len() {
        match b[j] {
            b'\\' if j + 1 < b.len() => j += 2,
            b'\\' => return Quoted::Open(j),
            c if c == q => {
                return if rune && j == i + 1 { Quoted::Open(j) } else { Quoted::Closed(j + 1) };
            }
            _ => j += 1,
        }
    }
    Quoted::Open(j.min(b.len()))
}

/// Web `NUMBER`: `0x…`, `0b…`, or digits with an optional fraction, exponent and one suffix letter.
fn scan_number(b: &[u8], i: usize) -> usize {
    let len = b.len();
    if b[i] == b'0' && i + 2 <= len {
        let radix = b.get(i + 1).copied();
        let digit: Option<fn(u8) -> bool> = match radix {
            Some(b'x' | b'X') => Some(|c: u8| c.is_ascii_hexdigit() || c == b'_'),
            Some(b'b' | b'B') => Some(|c: u8| matches!(c, b'0' | b'1' | b'_')),
            _ => None,
        };
        if let Some(digit) = digit {
            let mut end = i + 2;
            while end < len && digit(b[end]) {
                end += 1;
            }
            if end > i + 2 {
                return end;
            }
        }
    }
    let mut end = i + 1;
    while end < len && (b[end].is_ascii_digit() || b[end] == b'_') {
        end += 1;
    }
    if end + 1 < len && b[end] == b'.' && b[end + 1].is_ascii_digit() {
        end += 2;
        while end < len && b[end].is_ascii_digit() {
            end += 1;
        }
    }
    if end < len && matches!(b[end], b'e' | b'E') {
        let mut j = end + 1;
        if j < len && matches!(b[j], b'+' | b'-') {
            j += 1;
        }
        if j < len && b[j].is_ascii_digit() {
            while j < len && b[j].is_ascii_digit() {
                j += 1;
            }
            end = j;
        }
    }
    if end < len && matches!(b[end], b'f' | b'F' | b'L' | b'u' | b'U' | b'd' | b'D') {
        end += 1;
    }
    end
}

// --- markdown source ----------------------------------------------------------------------------------------------

/// Markdown source lines: headings are keywords, fences and code spans strings, quote / list / rule / table markers
/// operators, link text functions and link targets strings.
fn markdown_line(text: &str, state: LineState, spans: &mut Vec<Span>) -> LineState {
    let b = text.as_bytes();
    let indent = b.iter().take_while(|c| **c == b' ').count();
    let fence = |b: &[u8]| -> Option<(u8, u8)> {
        let tick = *b.get(indent)?;
        if indent > 3 || !matches!(tick, b'`' | b'~') {
            return None;
        }
        let n = b[indent..].iter().take_while(|c| **c == tick).count();
        (n >= 3).then_some((tick, n.min(255) as u8))
    };
    if let Mode::Fence { tick, len } = state.mode {
        push(spans, 0, b.len(), SyntaxKind::String);
        let closes = fence(b).is_some_and(|(t, n)| {
            t == tick && n >= len && b[indent + n as usize..].iter().all(u8::is_ascii_whitespace)
        });
        return if closes { LineState::default() } else { state };
    }
    if let Some((tick, len)) = fence(b) {
        push(spans, 0, b.len(), SyntaxKind::String);
        return LineState { mode: Mode::Fence { tick, len }, prev_dot: false };
    }
    let rest = &b[indent..];
    let hashes = rest.iter().take_while(|c| **c == b'#').count();
    if (1..=6).contains(&hashes) && rest.get(hashes).is_none_or(|c| *c == b' ') {
        push(spans, 0, b.len(), SyntaxKind::Keyword);
        return LineState::default();
    }
    let trimmed = text.trim();
    if trimmed.len() >= 3
        && (trimmed.bytes().all(|c| c == b'-' || c == b' ')
            || trimmed.bytes().all(|c| c == b'*' || c == b' ')
            || trimmed.bytes().all(|c| c == b'=' || c == b' '))
    {
        push(spans, 0, b.len(), SyntaxKind::Operator);
        return LineState::default();
    }
    // Block markers: quotes, bullets, ordered markers (plain text between them up to the marker).
    let covered = |spans: &Vec<Span>| spans.last().map_or(0, |s| s.end as usize);
    let mut i = indent;
    while b.get(i) == Some(&b'>') {
        push(spans, covered(spans), i, SyntaxKind::Plain);
        push(spans, i, i + 1, SyntaxKind::Operator);
        i += 1;
        while b.get(i) == Some(&b' ') {
            i += 1;
        }
    }
    if matches!(b.get(i), Some(b'-' | b'*' | b'+')) && b.get(i + 1).is_none_or(|c| *c == b' ') {
        push(spans, covered(spans), i, SyntaxKind::Plain);
        push(spans, i, i + 1, SyntaxKind::Operator);
        i += 1;
    } else {
        let digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if (1..=9).contains(&digits) && matches!(b.get(i + digits), Some(b'.' | b')')) {
            push(spans, covered(spans), i, SyntaxKind::Plain);
            push(spans, i, i + digits + 1, SyntaxKind::Operator);
            i += digits + 1;
        }
    }
    push(spans, covered(spans), i, SyntaxKind::Plain);
    // Inline: code spans, links, table pipes, in the line's first `MARKDOWN_INLINE_LIMIT` bytes (the rest of a longer
    // line stays plain). Each search is bounded so a line costs linear work in that prefix.
    let mut limit = b.len().min(MARKDOWN_INLINE_LIMIT);
    while !text.is_char_boundary(limit) {
        limit -= 1;
    }
    let (line, b) = (&text[..limit], &b[..limit]);
    // The last `)`: a link target needs one after its `(`, so a link opening past it is not searched for.
    let last_paren = line.rfind(')');
    // The shortest backtick run whose closing search failed: a run at least that long cannot close later either.
    let mut unclosed_ticks = usize::MAX;
    while i < b.len() {
        match b[i] {
            b'`' => {
                let n = b[i..].iter().take_while(|c| **c == b'`').count();
                let close =
                    if n >= unclosed_ticks { None } else { line[i + n..].find(&line[i..i + n]).map(|p| i + n + p + n) };
                if close.is_none() {
                    unclosed_ticks = unclosed_ticks.min(n);
                }
                let end = close.unwrap_or(i + n);
                push(spans, i, end, if close.is_some() { SyntaxKind::String } else { SyntaxKind::Plain });
                i = end;
            }
            b'[' => {
                // A link label holds no brackets, so it ends at the first bracket after `[`: a link when that is a
                // `]` followed by `(`, and a `)` closes the target.
                let link = line[i + 1..]
                    .find(['[', ']'])
                    .map(|p| i + 1 + p)
                    .filter(|&j| b[j] == b']' && b.get(j + 1) == Some(&b'('))
                    .map(|j| j + 1)
                    .filter(|&label_end| last_paren.is_some_and(|p| p > label_end))
                    .and_then(|label_end| line[label_end..].find(')').map(|close| (label_end, label_end + close + 1)));
                match link {
                    Some((label_end, end)) => {
                        push(spans, i, label_end, SyntaxKind::Function);
                        push(spans, label_end, end, SyntaxKind::String);
                        i = end;
                    }
                    None => {
                        push(spans, i, i + 1, SyntaxKind::Plain);
                        i += 1;
                    }
                }
            }
            b'|' => {
                push(spans, i, i + 1, SyntaxKind::Operator);
                i += 1;
            }
            _ => {
                let end = i + line[i..].find(['`', '[', '|']).unwrap_or(b.len() - i);
                push(spans, i, end, SyntaxKind::Plain);
                i = end;
            }
        }
    }
    push(spans, covered(spans), text.len(), SyntaxKind::Plain);
    LineState::default()
}

/// Markdown lines are scanned for inline syntax up to this many bytes; the rest of a longer line is plain.
const MARKDOWN_INLINE_LIMIT: usize = 4096;
