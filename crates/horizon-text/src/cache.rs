//! Content-keyed caches, so re-rendering never re-highlights or re-parses unchanged text.
//!
//! [`ContentCache`] maps `(tag, text)` to a shared value, keyed by a hash and confirmed by comparing the text (no
//! false hits), evicting the least recently used entry beyond a count or byte budget. [`TextCache`] is the app-wide
//! instance (a GPUI global) behind [`highlighted`] and [`markdown`]: call them from `render` with the current text;
//! the first call computes, every later call with the same text is a hash lookup plus one compare.
//!
//! Streaming text should not go through these (every chunk is new content): keep a [`crate::MarkdownDoc`] or
//! [`crate::Highlighter`] in the view and append to it. Finished messages and static code blocks should.

use crate::highlight::{HighlightedLine, Language, highlight};
use crate::markdown::MarkdownDoc;
use crate::syntax::{StyledCode, styled_code_from_lines, syntax_color};
use crate::SyntaxKind;
use gpui::{App, Font, Global};
use horizon_core::ActiveTheme;
use rustc_hash::{FxHashMap, FxHasher};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Hits, misses and evictions since creation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub entries: usize,
    pub bytes: usize,
}

struct Entry<V: ?Sized> {
    tag: u64,
    text: Box<str>,
    value: Arc<V>,
    last_used: u64,
}

/// A least-recently-used cache from `(tag, text)` to `Arc<V>`.
pub struct ContentCache<V: ?Sized> {
    entries: FxHashMap<u64, Vec<Entry<V>>>,
    max_entries: usize,
    max_bytes: usize,
    clock: u64,
    stats: CacheStats,
}

impl<V: ?Sized> ContentCache<V> {
    /// At most `max_entries` entries and `max_bytes` bytes of key text.
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        ContentCache { entries: FxHashMap::default(), max_entries, max_bytes, clock: 0, stats: CacheStats::default() }
    }

    pub fn stats(&self) -> CacheStats {
        self.stats
    }

    fn hash(tag: u64, text: &str) -> u64 {
        let mut hasher = FxHasher::default();
        tag.hash(&mut hasher);
        text.hash(&mut hasher);
        hasher.finish()
    }

    /// The cached value for `(tag, text)`, computing it with `compute` on a miss.
    pub fn get_or_insert_with(&mut self, tag: u64, text: &str, compute: impl FnOnce(&str) -> Arc<V>) -> Arc<V> {
        self.clock += 1;
        let hash = Self::hash(tag, text);
        if let Some(entry) =
            self.entries.get_mut(&hash).and_then(|bucket| bucket.iter_mut().find(|e| e.tag == tag && *e.text == *text))
        {
            entry.last_used = self.clock;
            self.stats.hits += 1;
            return entry.value.clone();
        }
        self.stats.misses += 1;
        let value = compute(text);
        self.entries.entry(hash).or_default().push(Entry {
            tag,
            text: text.into(),
            value: value.clone(),
            last_used: self.clock,
        });
        self.stats.entries += 1;
        self.stats.bytes += text.len();
        self.evict(hash, tag, text);
        value
    }

    /// Drops least recently used entries (never the one just inserted) until within budget.
    fn evict(&mut self, keep_hash: u64, keep_tag: u64, keep_text: &str) {
        while self.stats.entries > self.max_entries || (self.stats.bytes > self.max_bytes && self.stats.entries > 1) {
            let oldest = self
                .entries
                .iter()
                .flat_map(|(hash, bucket)| bucket.iter().enumerate().map(move |(ix, e)| (*hash, ix, e)))
                .filter(|(hash, _, e)| !(*hash == keep_hash && e.tag == keep_tag && *e.text == *keep_text))
                .min_by_key(|(_, _, e)| e.last_used)
                .map(|(hash, ix, _)| (hash, ix));
            let Some((hash, ix)) = oldest else { break };
            let bucket = self.entries.get_mut(&hash).expect("bucket of a found entry");
            let entry = bucket.swap_remove(ix);
            if bucket.is_empty() {
                self.entries.remove(&hash);
            }
            self.stats.entries -= 1;
            self.stats.bytes -= entry.text.len();
            self.stats.evictions += 1;
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.stats.entries = 0;
        self.stats.bytes = 0;
    }
}

/// The app-wide caches: highlighted code by `(language, code)`, styled code by `(language, font, colours, code)`,
/// parsed markdown by source.
pub struct TextCache {
    pub code: ContentCache<[HighlightedLine]>,
    pub styled: ContentCache<StyledCode>,
    pub markdown: ContentCache<MarkdownDoc>,
}

impl Default for TextCache {
    fn default() -> Self {
        TextCache {
            code: ContentCache::new(512, 16 << 20),
            styled: ContentCache::new(512, 16 << 20),
            markdown: ContentCache::new(512, 16 << 20),
        }
    }
}

impl Global for TextCache {}

impl TextCache {
    pub fn global(cx: &mut App) -> &mut TextCache {
        cx.default_global::<TextCache>()
    }
}

/// `code` highlighted as `language`, from the app-wide cache.
pub fn highlighted(code: &str, language: Language, cx: &mut App) -> Arc<[HighlightedLine]> {
    TextCache::global(cx).code.get_or_insert_with(language as u64, code, |code| highlight(code, language).into())
}

/// `code` as one multi-line text with a run per span, in `font` and the current theme's syntax colours, from the
/// app-wide cache (keyed by language, font, the colours and the code, so a theme switch is a new entry): ready for
/// `StyledText::new(styled.text.clone()).with_runs(styled.runs.clone())`. For short blocks (chat code fences, tool
/// output); long files belong in a virtualized list with per-line [`crate::code_runs`].
pub fn styled_code(code: &str, language: Language, font: &Font, cx: &mut App) -> Arc<StyledCode> {
    let colors = cx.theme().color;
    let mut hasher = FxHasher::default();
    language.hash(&mut hasher);
    font.family.hash(&mut hasher);
    font.weight.0.to_bits().hash(&mut hasher);
    for kind in SyntaxKind::ALL {
        let c = syntax_color(kind, &colors);
        [c.h, c.s, c.l, c.a].map(f32::to_bits).hash(&mut hasher);
    }
    let tag = hasher.finish();
    TextCache::global(cx)
        .styled
        .get_or_insert_with(tag, code, |code| Arc::new(styled_code_from_lines(&highlight(code, language), font, &colors)))
}

/// `source` parsed as a complete markdown document, from the app-wide cache.
pub fn markdown(source: &str, cx: &mut App) -> Arc<MarkdownDoc> {
    TextCache::global(cx).markdown.get_or_insert_with(0, source, |source| Arc::new(MarkdownDoc::parse(source)))
}
