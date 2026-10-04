//! Caches: the same content is computed once and shared; different content, language or theme misses; budgets evict
//! the least recently used entry.

use gpui::{TestAppContext, font};
use horizon_core::{Theme, ThemeName, ThemeOptions};
use horizon_text::{ContentCache, Language, TextCache, highlighted, markdown, styled_code};
use std::sync::Arc;

const CODE: &str = "fun post(invoice: Invoice): Receipt {\n    return ledger.record(invoice)\n}";

#[gpui::test]
fn highlighting_the_same_code_twice_hits(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let first = highlighted(CODE, Language::Kotlin, cx);
        let second = highlighted(CODE, Language::Kotlin, cx);
        assert!(Arc::ptr_eq(&first, &second), "the second call returns the cached lines");
        let other_language = highlighted(CODE, Language::Plain, cx);
        assert!(!Arc::ptr_eq(&first, &other_language));
        let stats = TextCache::global(cx).code.stats();
        assert_eq!((stats.hits, stats.misses, stats.entries), (1, 2, 2));
    });
}

#[gpui::test]
fn parsed_markdown_is_shared(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let source = "# Title\n\nSome **bold** text.";
        let a = markdown(source, cx);
        let b = markdown(source, cx);
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(a.blocks().len(), 2);
        let stats = TextCache::global(cx).markdown.stats();
        assert_eq!((stats.hits, stats.misses), (1, 1));
    });
}

#[gpui::test]
fn styled_code_is_keyed_by_theme(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(ThemeOptions::new(ThemeName::Light), cx);
        let mono = font("JetBrains Mono");
        let light = styled_code(CODE, Language::Kotlin, &mono, cx);
        assert!(Arc::ptr_eq(&light, &styled_code(CODE, Language::Kotlin, &mono, cx)), "same theme hits");
        assert_eq!(light.text.as_ref(), CODE);
        assert_eq!(light.runs.iter().map(|r| r.len).sum::<usize>(), CODE.len(), "runs cover the text");
        assert_eq!(light.line_count, 3);
        Theme::set(ThemeName::Dark, cx);
        let dark = styled_code(CODE, Language::Kotlin, &mono, cx);
        assert!(!Arc::ptr_eq(&light, &dark), "a theme switch is a new entry");
        assert_ne!(light.runs[0].color, dark.runs[0].color);
    });
}

#[test]
fn content_cache_compares_text_and_evicts_lru() {
    let mut cache: ContentCache<String> = ContentCache::new(2, 1 << 20);
    let mut computed = 0;
    let mut get = |cache: &mut ContentCache<String>, text: &str| {
        cache.get_or_insert_with(0, text, |t| {
            computed += 1;
            Arc::new(t.to_uppercase())
        })
    };
    assert_eq!(*get(&mut cache, "a"), "A");
    assert_eq!(*get(&mut cache, "b"), "B");
    assert_eq!(*get(&mut cache, "a"), "A"); // hit; "b" is now least recently used
    assert_eq!(*get(&mut cache, "c"), "C"); // evicts "b"
    assert_eq!(*get(&mut cache, "a"), "A"); // still cached
    let stats = cache.stats();
    assert_eq!((stats.hits, stats.misses, stats.evictions, stats.entries), (2, 3, 1, 2));
    assert_eq!(*get(&mut cache, "b"), "B"); // recomputed
    assert_eq!(computed, 4);

    // The byte budget evicts too, but never the entry just inserted.
    let mut cache: ContentCache<usize> = ContentCache::new(100, 10);
    cache.get_or_insert_with(0, "12345678", |t| Arc::new(t.len()));
    cache.get_or_insert_with(0, "abcdefgh", |t| Arc::new(t.len()));
    assert_eq!(cache.stats().entries, 1);
    cache.get_or_insert_with(0, "a very long text over budget", |t| Arc::new(t.len()));
    assert_eq!((cache.stats().entries, cache.stats().evictions), (1, 2));

    // Tags separate otherwise equal text.
    let mut cache: ContentCache<u64> = ContentCache::new(10, 1 << 20);
    let one = cache.get_or_insert_with(1, "x", |_| Arc::new(1));
    let two = cache.get_or_insert_with(2, "x", |_| Arc::new(2));
    assert_eq!((*one, *two), (1, 2));
}
