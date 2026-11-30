//! Markdown: a block model built on `pulldown-cmark` (CommonMark + GFM tables, strikethrough and task lists), with
//! **incremental append** for streamed text.
//!
//! A [`MarkdownDoc`] keeps its source and top-level [`Block`]s. [`MarkdownDoc::append`] re-parses only from the
//! last stable block boundary: the line after the block before the last block that follows a blank line (usually the last block; a
//! blank line closes every CommonMark block that a later line could otherwise extend, such as a table absorbing a
//! following `|` line). It diffs the re-parsed blocks against the old tail and reports a [`BlockSplice`]. Blocks are addressed by index, which is
//! stable under appends ([`BlockId`]); each carries a content [`fingerprint`](Block::fingerprint) so renderers can
//! cache per block. Inline runs (bold, italic, strikethrough, code, links) are resolved per block into an
//! [`Inline`]: one string plus runs that tile it.
//!
//! The result always equals a full parse of the same source (`tests/markdown.rs` checks every split point):
//! reference definitions found in earlier blocks are resolved for the tail through pulldown's broken-link callback,
//! and a reference definition that appears or changes in the tail triggers one full re-parse when an earlier block
//! may use it (its label appears in brackets before the tail; otherwise nothing before the tail can resolve to it).
//!
//! Links: a run carries a link only when `horizon_core::url::is_openable_url` passes its target (http, https,
//! mailto). Relative paths, `#` anchors and other schemes keep their label as plain text: a desktop app has no base
//! URL to resolve them against.
//!
//! While streaming, an opener on the last line that has not closed yet (`**`, `*`, a backtick) is hidden instead of
//! shown raw, unless the last line is inside an open code fence (the web Markdown's `hideDangling`).

use crate::highlight::Language;
use gpui::SharedString;
use horizon_core::url::is_openable_url;
use pulldown_cmark::{
    Alignment, BrokenLink, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd,
};
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::ops::Range;

/// A top-level block's index in [`MarkdownDoc::blocks`]: stable while text is appended (appends only change or add
/// blocks at the end).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u32);

/// One top-level block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub id: BlockId,
    /// Byte range in the source: from the start of the block's first line to its last non-blank character.
    pub source_range: Range<usize>,
    /// Hash of [`Block::kind`]: equal fingerprints mean equal content (cache key for rendered rows).
    pub fingerprint: u64,
    pub kind: BlockKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    Paragraph(Inline),
    /// `level` 1..=6.
    Heading { level: u8, text: Inline },
    Quote(Vec<BlockKind>),
    List(List),
    Code(CodeFence),
    Table(Table),
    /// A thematic break (`---`).
    Rule,
    /// Raw HTML, shown as text (never interpreted).
    Html(SharedString),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct List {
    /// The first number of an ordered list; `None` for bullets.
    pub start: Option<u64>,
    /// No blank lines between items (CommonMark "tight"): items render without paragraph spacing.
    pub tight: bool,
    pub items: Vec<ListItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ListItem {
    /// GFM task list: `Some(checked)`.
    pub task: Option<bool>,
    pub blocks: Vec<BlockKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CodeFence {
    /// The fence's info string (empty for indented code).
    pub info: SharedString,
    /// From the info string's first word ([`Language::from_fence`]).
    pub language: Language,
    /// The code, without the final newline.
    pub code: SharedString,
    /// The closing fence has arrived (always true for indented code).
    pub closed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableAlign {
    #[default]
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Table {
    pub align: Vec<TableAlign>,
    pub head: Vec<Inline>,
    pub rows: Vec<Vec<Inline>>,
}

/// Inline content: the text and the styled runs that tile it (adjacent runs differ in style or link).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Inline {
    pub text: SharedString,
    pub runs: Vec<InlineRun>,
}

impl Inline {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// `(text, run)` per run.
    pub fn pieces(&self) -> impl Iterator<Item = (&str, &InlineRun)> + '_ {
        self.runs.iter().map(|run| (&self.text[run.start as usize..run.end as usize], run))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InlineRun {
    pub start: u32,
    pub end: u32,
    pub style: InlineStyle,
    /// A link target the platform may open (`horizon_core::url::is_openable_url`: http, https, mailto); any other
    /// target keeps its label as plain text.
    pub link: Option<SharedString>,
}

impl InlineRun {
    pub fn len(&self) -> usize {
        (self.end - self.start) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InlineStyle {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
}

/// What changed in [`MarkdownDoc::blocks`]: blocks `start..start + removed` were replaced by
/// `start..start + inserted`. Feed it to `ListState::splice(start..start + removed, inserted)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockSplice {
    pub start: usize,
    pub removed: usize,
    pub inserted: usize,
}

impl BlockSplice {
    pub fn is_empty(&self) -> bool {
        self.removed == 0 && self.inserted == 0
    }

    pub fn old_range(&self) -> Range<usize> {
        self.start..self.start + self.removed
    }

    pub fn new_range(&self) -> Range<usize> {
        self.start..self.start + self.inserted
    }
}

/// A link reference definition: normalized label → (destination, title), with where it starts in the source.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Def {
    label: String,
    dest: String,
    title: String,
    start: usize,
}

impl Def {
    /// Same label, destination and title (wherever it starts).
    fn same_target(&self, other: &Def) -> bool {
        self.label == other.label && self.dest == other.dest && self.title == other.title
    }
}

/// Reference definitions before the tail's start, in source order; lookups return the first one per label (CommonMark:
/// the first definition wins).
#[derive(Clone, Debug, Default)]
struct PrefixDefs {
    list: Vec<Def>,
    /// Normalized label → index in `list` of its first definition.
    first: FxHashMap<String, usize>,
}

impl PrefixDefs {
    fn get(&self, label: &str) -> Option<&Def> {
        self.first.get(label).map(|&ix| &self.list[ix])
    }

    fn contains(&self, label: &str) -> bool {
        self.first.contains_key(label)
    }

    fn clear(&mut self) {
        self.list.clear();
        self.first.clear();
    }

    /// Appends a definition after every stored one.
    fn push(&mut self, def: Def) {
        self.first.entry(def.label.clone()).or_insert(self.list.len());
        self.list.push(def);
    }

    /// Removes the definitions starting at or after `start`, in source order.
    fn split_off(&mut self, start: usize) -> Vec<Def> {
        let at = self.list.partition_point(|d| d.start < start);
        let moved = self.list.split_off(at);
        for (ix, def) in moved.iter().enumerate() {
            if self.first.get(&def.label) == Some(&(at + ix)) {
                self.first.remove(&def.label);
            }
        }
        moved
    }
}

/// A markdown document that grows by appends (streaming) and re-parses only its tail.
#[derive(Clone, Debug, Default)]
pub struct MarkdownDoc {
    source: String,
    blocks: Vec<Block>,
    streaming: bool,
    /// Reference definitions before the tail's start (stable).
    prefix_defs: PrefixDefs,
    /// Reference definitions at or after the last block's start, as of the last parse.
    tail_defs: Vec<Def>,
    /// `label_key`s of the `[...]` contents before the tail's start: every label a stable block could reference.
    prefix_labels: FxHashSet<String>,
    full_parses: usize,
    tail_parses: usize,
}

impl MarkdownDoc {
    /// A complete document.
    pub fn parse(source: &str) -> Self {
        let mut doc = MarkdownDoc::default();
        doc.source.push_str(source);
        doc.reparse_full();
        doc
    }

    /// A document whose text is still arriving: dangling inline openers on the last line are hidden until
    /// [`MarkdownDoc::finish`].
    pub fn streaming(source: &str) -> Self {
        let mut doc = MarkdownDoc { streaming: true, ..MarkdownDoc::default() };
        doc.source.push_str(source);
        doc.reparse_full();
        doc
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub fn is_streaming(&self) -> bool {
        self.streaming
    }

    /// Blocks that appended text can no longer change: those before [`MarkdownDoc::tail_index`] while streaming,
    /// all of them once finished.
    pub fn stable_len(&self) -> usize {
        if self.streaming { self.tail_index() } else { self.blocks.len() }
    }

    /// The first block an append may change: the last block that starts after a blank line and does not follow a
    /// list (or the first block). Later text can join a block to the one before it: `|` after a table becomes a row
    /// once text follows it, a setext underline turns a paragraph into a heading, and `5.` after a blank line
    /// becomes the next item of an ordered list above once a space follows. Those re-parse together.
    pub fn tail_index(&self) -> usize {
        let mut ix = self.blocks.len().saturating_sub(1);
        while ix > 0
            && (!after_blank_line(&self.source, self.blocks[ix].source_range.start)
                || matches!(self.blocks[ix - 1].kind, BlockKind::List(_)))
        {
            ix -= 1;
        }
        ix
    }

    /// `(full, tail)` parses so far (full: the first parse, `set_source` with a non-append change, a reference
    /// definition in the tail that an earlier block may use; tail: appends).
    pub fn parse_counts(&self) -> (usize, usize) {
        (self.full_parses, self.tail_parses)
    }

    /// Appends text and re-parses from the start of block [`MarkdownDoc::tail_index`].
    pub fn append(&mut self, text: &str) -> BlockSplice {
        if text.is_empty() {
            return BlockSplice::default();
        }
        self.source.push_str(text);
        self.reparse_tail()
    }

    /// Ends streaming: the last line's dangling openers show as typed.
    pub fn finish(&mut self) -> BlockSplice {
        if !self.streaming {
            return BlockSplice::default();
        }
        self.streaming = false;
        self.reparse_tail()
    }

    /// Replaces the source: an append when `source` extends the current one, else a full re-parse diffed against
    /// the old blocks.
    pub fn set_source(&mut self, source: &str) -> BlockSplice {
        if let Some(added) = source.strip_prefix(self.source.as_str()) {
            return self.append(added);
        }
        self.source.clear();
        self.source.push_str(source);
        let old = std::mem::take(&mut self.blocks);
        self.reparse_full();
        let new = std::mem::take(&mut self.blocks);
        let splice = diff(&old, &new, 0);
        self.blocks = new;
        splice
    }

    fn reparse_full(&mut self) {
        self.full_parses += 1;
        self.prefix_defs.clear();
        let parsed = parse_region(&self.source, 0, self.streaming, &PrefixDefs::default());
        self.blocks = parsed.blocks.into_iter().enumerate().map(|(ix, (range, kind))| block(ix, range, kind)).collect();
        self.split_defs(parsed.defs);
        self.prefix_labels.clear();
        bracket_labels(&self.source[..self.tail_start()], &mut self.prefix_labels);
    }

    /// Moves definitions before the tail's start into `prefix_defs`; keeps the rest as `tail_defs`.
    fn split_defs(&mut self, defs: Vec<Def>) {
        let tail_start = self.tail_start();
        self.tail_defs.clear();
        for def in defs {
            if def.start < tail_start {
                self.prefix_defs.push(def);
            } else {
                self.tail_defs.push(def);
            }
        }
    }

    /// Where a tail re-parse starts: the line after the last stable block, so blank lines and link reference
    /// definitions between it and the tail (not blocks themselves) are parsed with the tail, as in a full parse.
    fn tail_start(&self) -> usize {
        match self.tail_index() {
            0 => 0,
            ix => {
                let end = self.blocks[ix - 1].source_range.end;
                self.source[end..].find('\n').map_or(self.source.len(), |p| end + p + 1)
            }
        }
    }

    fn reparse_tail(&mut self) -> BlockSplice {
        let keep = self.tail_index();
        let from = self.tail_start();
        let parsed = parse_region(&self.source, from, self.streaming, &self.prefix_defs);
        // A definition that is new, changed or gone changes how earlier blocks resolve only if one of them uses its
        // label; one that shadows an earlier label resolves differently in a full parse (first definition wins).
        // Either way: parse in full. Appends change the last definitions, so only those after the common prefix of
        // the old and new lists count as changed.
        let same = parsed.defs.iter().zip(&self.tail_defs).take_while(|(a, b)| a.same_target(b)).count();
        let mut changed = parsed.defs[same..].iter().chain(&self.tail_defs[same..]);
        let defs_changed = changed.any(|d| self.prefix_labels.contains(&label_key(&d.label)))
            || parsed.defs.iter().any(|d| self.prefix_defs.contains(&d.label));
        if defs_changed {
            let old = std::mem::take(&mut self.blocks);
            self.reparse_full();
            let new = std::mem::take(&mut self.blocks);
            let splice = diff(&old, &new, 0);
            self.blocks = new;
            return splice;
        }
        self.tail_parses += 1;
        let new: Vec<Block> =
            parsed.blocks.into_iter().enumerate().map(|(i, (range, kind))| block(keep + i, range, kind)).collect();
        let splice = diff(&self.blocks[keep..], &new, keep);
        self.blocks.truncate(keep);
        self.blocks.extend(new);
        self.split_defs(parsed.defs);
        let to = self.tail_start();
        if to > from {
            // Blocks that just became stable: their labels join the prefix.
            bracket_labels(&self.source[from..to], &mut self.prefix_labels);
        } else if to < from {
            // The tail grew backwards (text after a block turned out to be a definition, not a block): definitions
            // between the new and the old start belong to the tail again. The prefix labels stay a superset.
            let mut moved = self.prefix_defs.split_off(to);
            moved.append(&mut self.tail_defs);
            self.tail_defs = moved;
        }
        splice
    }
}

/// Adds the normalized contents of `[...]` in `text` to `labels`: every label a reference link in `text` could use,
/// plus many that are not labels. A superset on purpose: each `]` (escaped or not) closes the text since the last
/// `[` (escaped or not), and an unescaped `]` also the text since the last unescaped `[`; labels with backslashes are
/// added with and without them. (pulldown reads `[c]\[a]` as a reference to `a`.)
fn bracket_labels(text: &str, labels: &mut FxHashSet<String>) {
    let mut add = |start: Option<usize>, end: usize| {
        let Some(start) = start else { return };
        let label = &text[start..end];
        if label.contains('\\') {
            labels.insert(label_key(&normalize_label(&label.replace('\\', ""))));
        }
        labels.insert(label_key(&normalize_label(label)));
    };
    // After the last `[` of any kind, and after the last unescaped `[`.
    let (mut any_open, mut open) = (None, None);
    let mut escaped = false;
    for (i, c) in text.bytes().enumerate() {
        match c {
            b'[' => {
                any_open = Some(i + 1);
                if !escaped {
                    open = Some(i + 1);
                }
            }
            b']' => {
                add(any_open.take(), i);
                if !escaped {
                    add(open.take(), i);
                }
            }
            _ => {}
        }
        escaped = c == b'\\' && !escaped;
    }
}

/// Whether the line before `start` (a line start) is blank.
fn after_blank_line(source: &str, start: usize) -> bool {
    let Some(before) = source[..start].strip_suffix('\n') else { return start == 0 };
    let line = &before[before.rfind('\n').map_or(0, |p| p + 1)..];
    line.trim().is_empty()
}

fn block(ix: usize, source_range: Range<usize>, kind: BlockKind) -> Block {
    let mut hasher = FxHasher::default();
    kind.hash(&mut hasher);
    Block { id: BlockId(ix as u32), source_range, fingerprint: hasher.finish(), kind }
}

/// The splice turning `old` into `new` (both starting at block `offset`): the common prefix is kept.
fn diff(old: &[Block], new: &[Block], offset: usize) -> BlockSplice {
    let same = old.iter().zip(new).take_while(|(a, b)| a.fingerprint == b.fingerprint && a.kind == b.kind).count();
    BlockSplice { start: offset + same, removed: old.len() - same, inserted: new.len() - same }
}

// --- parsing a region ----------------------------------------------------------------------------------------------

struct Parsed {
    /// Absolute source ranges (from line starts) and kinds.
    blocks: Vec<(Range<usize>, BlockKind)>,
    defs: Vec<Def>,
}

fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
}

/// CommonMark label matching: case-insensitive, inner whitespace collapsed. (pulldown folds full Unicode case;
/// this lowercases, which differs only for a few special-cased characters.)
fn normalize_label(label: &str) -> String {
    label.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A normalized label's key in `MarkdownDoc::prefix_labels`: closer to pulldown's full Unicode case folding than
/// [`normalize_label`] (`Straße` and `STRASSE` share a key), so the set does not miss a label pulldown would match.
fn label_key(label: &str) -> String {
    if label.is_ascii() { label.to_owned() } else { label.to_uppercase().to_lowercase() }
}

/// Parses `source[from..]` (`from` is a line start outside any block). While `streaming`, the last line's dangling
/// openers are hidden unless it is inside an open code fence.
fn parse_region(source: &str, from: usize, streaming: bool, defs: &PrefixDefs) -> Parsed {
    let text = &source[from..];
    let parsed = parse_text(text, defs);
    if !streaming || parsed.ends_in_open_fence {
        return finish_region(source, from, parsed, &[]);
    }
    match hide_dangling(text) {
        Some((hidden, cuts)) => finish_region(source, from, parse_text(&hidden, defs), &cuts),
        None => finish_region(source, from, parsed, &[]),
    }
}

struct RawParse {
    blocks: Vec<(Range<usize>, BlockKind)>,
    defs: Vec<(String, String, String, usize)>,
    ends_in_open_fence: bool,
}

/// Maps a position in hidden text back to the source text (`cuts`: ascending `(position, len)` removals). A
/// position at a cut stays before the removed text (range ends exclude it; block starts are widened to the line).
fn unhide(mut pos: usize, cuts: &[(usize, usize)]) -> usize {
    for &(at, len) in cuts {
        if pos > at {
            pos += len;
        }
    }
    pos
}

fn finish_region(source: &str, from: usize, raw: RawParse, cuts: &[(usize, usize)]) -> Parsed {
    let line_start = |pos: usize| source[..pos].rfind('\n').map_or(0, |p| p + 1);
    let blocks = raw
        .blocks
        .into_iter()
        .map(|(range, kind)| {
            let start = line_start(from + unhide(range.start, cuts));
            let end = (from + unhide(range.end, cuts)).min(source.len());
            // Trailing blank lines belong to a block or not depending on what follows; leave them out.
            (start..start + source[start..end].trim_end().len(), kind)
        })
        .collect();
    let defs = raw
        .defs
        .into_iter()
        .map(|(label, dest, title, start)| Def { label, dest, title, start: from + unhide(start, cuts) })
        .collect();
    Parsed { blocks, defs }
}

fn parse_text(text: &str, defs: &PrefixDefs) -> RawParse {
    let callback = |link: BrokenLink<'_>| {
        defs.get(&normalize_label(&link.reference))
            .map(|def| (CowStr::from(def.dest.clone()), CowStr::from(def.title.clone())))
    };
    let parser = Parser::new_with_broken_link_callback(text, options(), Some(callback)).into_offset_iter();
    let mut found: Vec<(String, String, String, usize)> = parser
        .reference_definitions()
        .iter()
        .map(|(label, def)| {
            let title = def.title.as_deref().unwrap_or("").to_owned();
            (normalize_label(label), def.dest.to_string(), title, def.span.start)
        })
        .collect();
    found.sort_by_key(|d| d.3);
    let mut builder = Builder { events: parser.peekable(), text, open_fence: false };
    let blocks = builder.top();
    RawParse { blocks, defs: found, ends_in_open_fence: builder.open_fence }
}

struct Builder<'a, I: Iterator<Item = (Event<'a>, Range<usize>)>> {
    events: std::iter::Peekable<I>,
    text: &'a str,
    /// The last code block parsed in the current top-level block has no closing fence yet.
    open_fence: bool,
}

impl<'a, I: Iterator<Item = (Event<'a>, Range<usize>)>> Builder<'a, I> {
    fn top(&mut self) -> Vec<(Range<usize>, BlockKind)> {
        let mut out = Vec::new();
        while let Some((event, range)) = self.events.next() {
            // `open_fence` describes the last top-level block only (set by a code block anywhere inside it).
            self.open_fence = false;
            let kind = match event {
                Event::Start(tag) => self.block(tag, range.clone()),
                Event::Rule => Some(BlockKind::Rule),
                _ => None,
            };
            if let Some(kind) = kind {
                out.push((range, kind));
            }
        }
        out
    }

    /// The block opened by `tag` (its `Start` already consumed); `None` for blocks this model drops.
    fn block(&mut self, tag: Tag<'a>, range: Range<usize>) -> Option<BlockKind> {
        Some(match tag {
            Tag::Paragraph => BlockKind::Paragraph(self.inline(TagEnd::Paragraph)),
            Tag::Heading { level, .. } => {
                BlockKind::Heading { level: level as u8, text: self.inline(TagEnd::Heading(level)) }
            }
            Tag::BlockQuote(kind) => BlockKind::Quote(self.blocks_until(TagEnd::BlockQuote(kind))),
            Tag::List(start) => self.list(start),
            Tag::CodeBlock(kind) => {
                let (info, fenced) = match kind {
                    CodeBlockKind::Fenced(info) => (info.to_string(), true),
                    CodeBlockKind::Indented => (String::new(), false),
                };
                let mut code = String::new();
                for (event, _) in self.events.by_ref() {
                    match event {
                        Event::Text(text) => code.push_str(&text),
                        Event::End(TagEnd::CodeBlock) => break,
                        _ => {}
                    }
                }
                if code.ends_with('\n') {
                    code.pop();
                }
                let closed = !fenced || fence_closed(&self.text[range]);
                self.open_fence = !closed;
                BlockKind::Code(CodeFence {
                    language: Language::from_fence(&info),
                    info: info.into(),
                    code: code.into(),
                    closed,
                })
            }
            Tag::HtmlBlock => {
                let mut html = String::new();
                for (event, _) in self.events.by_ref() {
                    match event {
                        Event::Html(text) | Event::Text(text) => html.push_str(&text),
                        Event::End(TagEnd::HtmlBlock) => break,
                        _ => {}
                    }
                }
                if html.ends_with('\n') {
                    html.pop();
                }
                BlockKind::Html(html.into())
            }
            Tag::Table(align) => self.table(align),
            other => {
                // Not enabled (footnotes, definition lists, metadata): skip to the matching end.
                self.skip(other.to_end());
                return None;
            }
        })
    }

    fn skip(&mut self, end: TagEnd) {
        for (event, _) in self.events.by_ref() {
            if event == Event::End(end) {
                break;
            }
        }
    }

    /// Inline content until `end`.
    fn inline(&mut self, end: TagEnd) -> Inline {
        let mut inline = InlineBuilder::default();
        for (event, _) in self.events.by_ref() {
            if event == Event::End(end) {
                break;
            }
            inline.event(event);
        }
        inline.finish()
    }

    /// Child blocks until `end`; inline content directly inside (tight list items) becomes a paragraph.
    fn blocks_until(&mut self, end: TagEnd) -> Vec<BlockKind> {
        self.children(end, &mut |_| {}).0
    }

    /// Child blocks until `end`, reporting non-block events (task markers) to `other`. Returns the blocks and
    /// whether an explicit paragraph was among them (a loose list item).
    fn children(&mut self, end: TagEnd, other: &mut dyn FnMut(&Event<'a>)) -> (Vec<BlockKind>, bool) {
        let mut blocks = Vec::new();
        let mut loose = false;
        let mut implicit = InlineBuilder::default();
        while let Some((event, range)) = self.events.next() {
            match event {
                Event::End(e) if e == end => break,
                Event::Start(tag) if is_block(&tag) => {
                    implicit.flush_into(&mut blocks);
                    loose |= matches!(tag, Tag::Paragraph);
                    blocks.extend(self.block(tag, range));
                }
                Event::Rule => {
                    implicit.flush_into(&mut blocks);
                    blocks.push(BlockKind::Rule);
                }
                Event::TaskListMarker(_) => other(&event),
                event => implicit.event(event),
            }
        }
        implicit.flush_into(&mut blocks);
        (blocks, loose)
    }

    fn list(&mut self, start: Option<u64>) -> BlockKind {
        let ordered = start.is_some();
        let mut items = Vec::new();
        let mut tight = true;
        while let Some((event, _)) = self.events.next() {
            match event {
                Event::Start(Tag::Item) => {
                    let mut task = None;
                    let (blocks, loose) = self.children(TagEnd::Item, &mut |event| {
                        if let Event::TaskListMarker(checked) = event {
                            task = Some(*checked);
                        }
                    });
                    tight &= !loose;
                    items.push(ListItem { task, blocks });
                }
                Event::End(TagEnd::List(o)) if o == ordered => break,
                _ => {}
            }
        }
        BlockKind::List(List { start, tight, items })
    }

    fn table(&mut self, align: Vec<Alignment>) -> BlockKind {
        let align = align
            .into_iter()
            .map(|a| match a {
                Alignment::None => TableAlign::None,
                Alignment::Left => TableAlign::Left,
                Alignment::Center => TableAlign::Center,
                Alignment::Right => TableAlign::Right,
            })
            .collect();
        let mut head = Vec::new();
        let mut rows = Vec::new();
        let mut row = Vec::new();
        while let Some((event, _)) = self.events.next() {
            match event {
                Event::Start(Tag::TableCell) => row.push(self.inline(TagEnd::TableCell)),
                Event::End(TagEnd::TableHead) => head = std::mem::take(&mut row),
                Event::End(TagEnd::TableRow) => rows.push(std::mem::take(&mut row)),
                Event::End(TagEnd::Table) => break,
                _ => {}
            }
        }
        BlockKind::Table(Table { align, head, rows })
    }
}

fn is_block(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Paragraph
            | Tag::Heading { .. }
            | Tag::BlockQuote(_)
            | Tag::CodeBlock(_)
            | Tag::HtmlBlock
            | Tag::List(_)
            | Tag::Table(_)
            | Tag::FootnoteDefinition(_)
            | Tag::DefinitionList
            | Tag::MetadataBlock(_)
    )
}

/// Whether a fenced code block's source ends with its closing fence.
fn fence_closed(source: &str) -> bool {
    let mut lines = source.trim_end_matches(['\n', '\r']).lines();
    let Some(open) = lines.next() else { return false };
    let open = open.trim_start();
    let Some(tick) = open.chars().next() else { return false };
    let len = open.chars().take_while(|c| *c == tick).count();
    let Some(last) = lines.last() else { return false };
    let last = last.trim();
    last.chars().take_while(|c| *c == tick).count() >= len && last.chars().all(|c| c == tick)
}

#[derive(Default)]
struct InlineBuilder {
    text: String,
    runs: Vec<InlineRun>,
    bold: u16,
    italic: u16,
    strike: u16,
    links: Vec<Option<SharedString>>,
}

impl InlineBuilder {
    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Text(text) => self.push(&text, false),
            Event::Code(text) | Event::InlineMath(text) | Event::DisplayMath(text) => self.push(&text, true),
            Event::Html(text) | Event::InlineHtml(text) => self.push(&text, false),
            Event::SoftBreak => self.push(" ", false),
            Event::HardBreak => self.push("\n", false),
            Event::FootnoteReference(label) => self.push(&format!("[^{label}]"), false),
            Event::Start(Tag::Emphasis) => self.italic += 1,
            Event::End(TagEnd::Emphasis) => self.italic = self.italic.saturating_sub(1),
            Event::Start(Tag::Strong) => self.bold += 1,
            Event::End(TagEnd::Strong) => self.bold = self.bold.saturating_sub(1),
            Event::Start(Tag::Strikethrough) => self.strike += 1,
            Event::End(TagEnd::Strikethrough) => self.strike = self.strike.saturating_sub(1),
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                self.links.push(is_openable_url(&dest_url).then(|| SharedString::from(dest_url.to_string())));
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                self.links.pop();
            }
            _ => {}
        }
    }

    fn push(&mut self, text: &str, code: bool) {
        if text.is_empty() {
            return;
        }
        let style = InlineStyle { bold: self.bold > 0, italic: self.italic > 0, strike: self.strike > 0, code };
        let link = self.links.last().cloned().flatten();
        let start = self.text.len() as u32;
        self.text.push_str(text);
        let end = self.text.len() as u32;
        if let Some(last) = self.runs.last_mut()
            && last.style == style
            && last.link == link
        {
            last.end = end;
            return;
        }
        self.runs.push(InlineRun { start, end, style, link });
    }

    fn finish(self) -> Inline {
        Inline { text: self.text.into(), runs: self.runs }
    }

    /// Ends an implicit paragraph (inline content directly in a tight list item).
    fn flush_into(&mut self, blocks: &mut Vec<BlockKind>) {
        if !self.text.is_empty() {
            blocks.push(BlockKind::Paragraph(std::mem::take(self).finish()));
        }
    }
}

/// Web `isExternalUrl`: links that open outside the app.
pub fn is_external_url(url: &str) -> bool {
    let lower = url.trim_matches(|c: char| c <= ' ').to_ascii_lowercase();
    lower.starts_with("http:") || lower.starts_with("https:")
}

/// Web `hideDangling`, on the last line: an odd backtick, else an odd `**` and an odd `*` (after the list marker)
/// are removed. Returns the text and the removals (ascending `(position, len)`), or `None` if nothing dangles.
fn hide_dangling(text: &str) -> Option<(String, Vec<(usize, usize)>)> {
    let nl = text.rfind('\n').map_or(0, |p| p + 1);
    let line = &text[nl..];
    let trimmed = line.trim_start();
    if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
        return None; // a fence line (the web strips a backtick from a closing fence here and leaves the block open)
    }
    if line.matches('`').count() % 2 == 1 {
        let k = nl + line.rfind('`')?;
        return Some((format!("{}{}", &text[..k], &text[k + 1..]), vec![(k, 1)]));
    }
    let bullet = bullet_len(line);
    let body_at = nl + bullet;
    let mut body: Cow<'_, str> = Cow::Borrowed(&text[body_at..]);
    let mut cuts = Vec::new();
    if body.matches("**").count() % 2 == 1 {
        let k = body.rfind("**")?;
        cuts.push((body_at + k, 2));
        body = Cow::Owned(format!("{}{}", &body[..k], &body[k + 2..]));
    }
    if body.replace("**", "").matches('*').count() % 2 == 1 {
        let k = body.rfind('*')?;
        // `k` is in the body after the `**` cut; map it to the source.
        let at = cuts.first().map_or(body_at + k, |&(cut, len)| if body_at + k >= cut { body_at + k + len } else { body_at + k });
        cuts.push((at, 1));
        body = Cow::Owned(format!("{}{}", &body[..k], &body[k + 1..]));
    }
    if cuts.is_empty() {
        return None;
    }
    cuts.sort_unstable();
    Some((format!("{}{}", &text[..body_at], body), cuts))
}

/// Length of a list marker prefix (`/^\s*(?:[-*+]|\d+[.)])\s+/`), 0 if none.
fn bullet_len(line: &str) -> usize {
    let b = line.as_bytes();
    let mut i = b.iter().take_while(|c| c.is_ascii_whitespace()).count();
    match b.get(i) {
        Some(b'-' | b'*' | b'+') => i += 1,
        Some(c) if c.is_ascii_digit() => {
            i += b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            if !matches!(b.get(i), Some(b'.' | b')')) {
                return 0;
            }
            i += 1;
        }
        _ => return 0,
    }
    let spaces = b[i..].iter().take_while(|c| c.is_ascii_whitespace()).count();
    if spaces == 0 { 0 } else { i + spaces }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_openable_targets_are_links() {
        let links = |source: &str| match &MarkdownDoc::parse(source).blocks()[0].kind {
            BlockKind::Paragraph(inline) => inline.runs.iter().filter_map(|r| r.link.clone()).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        assert_eq!(links("[a](https://example.com) [m](mailto:a@b.c)"), ["https://example.com", "mailto:a@b.c"]);
        for source in [
            "[a](docs/rate-table)",
            "[a](#anchor)",
            "[a](/Applications/Calculator.app)",
            "[a](~/x)",
            "[a](file:///etc/passwd)",
            "[a](smb://host/share)",
            "[a](javascript:alert(1))",
            "[a](data:text/html,x)",
            "[a](//evil.example)",
            "[a](%6Aavascript:alert(1))",
            "[a](<\u{a0}https://example.com>)",
        ] {
            assert_eq!(links(source), Vec::<SharedString>::new(), "{source}");
        }
    }

    #[test]
    fn bracket_labels_cover_reference_forms() {
        let mut labels = FxHashSet::default();
        bracket_labels("[Full][Ref  One] [collapsed][] [short] [c]\\[esc] [a\\]b] `[code]` [Straße]", &mut labels);
        for label in ["full", "ref one", "collapsed", "", "short", "c", "esc", "a\\]b", "a]b", "a\\", "a", "code"] {
            assert!(labels.contains(label), "{label:?} in {labels:?}");
        }
        assert!(labels.contains(&label_key(&normalize_label("STRASSE"))), "{labels:?}");
    }

    #[test]
    fn dangling_openers_on_the_last_line() {
        assert_eq!(hide_dangling("a **bold").map(|h| h.0).as_deref(), Some("a bold"));
        assert_eq!(hide_dangling("x\n- *it").map(|h| h.0).as_deref(), Some("x\n- it"));
        assert_eq!(hide_dangling("call `post").map(|h| h.0).as_deref(), Some("call post"));
        assert_eq!(hide_dangling("**a** b").map(|h| h.0), None);
        let (hidden, cuts) = hide_dangling("**a *b").unwrap();
        assert_eq!(hidden, "a b");
        assert_eq!(cuts, vec![(0, 2), (4, 1)]);
    }
}
