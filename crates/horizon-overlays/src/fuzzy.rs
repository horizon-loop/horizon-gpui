//! Fuzzy matching for the command palette (port of web `lib/fuzzy.ts`): a case-insensitive subsequence match whose
//! score rewards consecutive runs and word-start hits and lightly penalises gaps and late starts; the best-scoring
//! alignment wins. After the first character a match may only move into another word on that word's first
//! character, so "rate" matches `RateTable` but not "Reformat Code".
//!
//! Built for re-filtering a few hundred items per keystroke: [`Target`] precomputes each label's lowercase chars,
//! word starts and word indices once, and [`Matcher`] reuses its DP tables across calls (no allocation per item
//! once warm).

use std::ops::Range;

const WORD_START: f32 = 5.;
const CONSECUTIVE: f32 = 4.;
const GAP: f32 = 0.05;
const LEAD: f32 = 0.01;

/// A label prepared for matching.
#[derive(Clone, Debug)]
pub struct Target {
    lower: Vec<char>,
    /// Byte offset of each char in the original text, plus the text length.
    bytes: Vec<usize>,
    starts: Vec<bool>,
    word: Vec<u32>,
}

impl Target {
    pub fn new(text: &str) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let mut bytes: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        bytes.push(text.len());
        let lower = chars.iter().map(|&c| c.to_lowercase().next().unwrap_or(c)).collect();
        let starts: Vec<bool> = (0..chars.len()).map(|i| word_start(&chars, i)).collect();
        let mut word = Vec::with_capacity(chars.len());
        let mut w = 0u32;
        for (j, &start) in starts.iter().enumerate() {
            if start && j > 0 {
                w += 1;
            }
            word.push(w);
        }
        Target { lower, bytes, starts, word }
    }
}

fn is_upper(c: char) -> bool {
    c.is_uppercase()
}

/// A word start: the first character, one after a separator, a lower-to-upper camel hump, a letter after a digit, or
/// the last capital of an acronym run before a lowercase letter (the P in `HTMLParser`).
fn word_start(text: &[char], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let prev = text[i - 1];
    let c = text[i];
    if !prev.is_ascii_alphanumeric() {
        return true;
    }
    if is_upper(c) && !is_upper(prev) {
        return true;
    }
    if is_upper(c) && is_upper(prev) && i >= 2 && is_upper(text[i - 2]) {
        if let Some(&next) = text.get(i + 1) {
            if next.to_uppercase().next() != Some(next) {
                return true;
            }
        }
    }
    prev.is_ascii_digit() && c.is_ascii_alphabetic()
}

/// A match: its score and the matched byte ranges of the label (merged runs, for [`horizon_core::prelude::Highlight`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub score: f32,
    pub ranges: Vec<Range<usize>>,
}

/// Reusable DP scratch space. One per palette.
#[derive(Default)]
pub struct Matcher {
    query: Vec<char>,
    best: Vec<f32>,
    from: Vec<i32>,
}

impl Matcher {
    /// Sets the query for the following [`Matcher::score`] calls.
    pub fn set_query(&mut self, query: &str) {
        self.query.clear();
        self.query.extend(query.chars().map(|c| c.to_lowercase().next().unwrap_or(c)));
    }

    pub fn query_is_empty(&self) -> bool {
        self.query.is_empty()
    }

    /// The best alignment of the query in `target`, or `None`. An empty query matches everything with score 0.
    pub fn score(&mut self, target: &Target) -> Option<Match> {
        let (m, n) = (self.query.len(), target.lower.len());
        if m == 0 {
            return Some(Match { score: 0., ranges: Vec::new() });
        }
        if m > n {
            return None;
        }
        // Quick reject: the query must be a subsequence at all.
        let mut qi = 0;
        for &c in &target.lower {
            if c == self.query[qi] {
                qi += 1;
                if qi == m {
                    break;
                }
            }
        }
        if qi < m {
            return None;
        }

        self.best.clear();
        self.best.resize(m * n, f32::NEG_INFINITY);
        self.from.clear();
        self.from.resize(m * n, -1);
        let (best, from) = (&mut self.best, &mut self.from);
        for i in 0..m {
            let q = self.query[i];
            for j in i..n {
                if target.lower[j] != q {
                    continue;
                }
                let own = 1. + if target.starts[j] { WORD_START } else { 0. };
                let at = i * n + j;
                if i == 0 {
                    best[at] = own - LEAD * j as f32;
                    continue;
                }
                for k in (i - 1)..j {
                    let prev = best[(i - 1) * n + k];
                    if prev == f32::NEG_INFINITY {
                        continue;
                    }
                    if target.word[k] != target.word[j] && !target.starts[j] {
                        continue;
                    }
                    let score = prev + own + if k + 1 == j { CONSECUTIVE } else { -GAP * (j - k - 1) as f32 };
                    if score > best[at] {
                        best[at] = score;
                        from[at] = k as i32;
                    }
                }
            }
        }

        let mut end = None;
        let mut score = f32::NEG_INFINITY;
        for j in 0..n {
            let s = best[(m - 1) * n + j];
            if s > score {
                score = s;
                end = Some(j);
            }
        }
        let end = end?;

        let mut ranges: Vec<Range<usize>> = Vec::new();
        let mut j = end as i32;
        for i in (0..m).rev() {
            let at = j as usize;
            let range = target.bytes[at]..target.bytes[at + 1];
            match ranges.last_mut() {
                Some(last) if last.start == range.end => last.start = range.start,
                _ => ranges.push(range),
            }
            j = from[i * n + at];
        }
        ranges.reverse();
        Some(Match { score, ranges })
    }
}

/// One-shot convenience: `fuzzy_match("rate", "RateTable.kt")`.
pub fn fuzzy_match(query: &str, text: &str) -> Option<Match> {
    let mut matcher = Matcher::default();
    matcher.set_query(query);
    matcher.score(&Target::new(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_boundaries() {
        assert!(fuzzy_match("rate", "RateTable.kt").is_some());
        assert!(fuzzy_match("rate", "Reformat Code").is_none());
        assert_eq!(fuzzy_match("rt", "RateTable").unwrap().ranges, vec![0..1, 4..5]);
        assert_eq!(fuzzy_match("rate", "computeRate").unwrap().ranges, vec![7..11]);
        assert_eq!(fuzzy_match("hp", "HTMLParser").unwrap().ranges, vec![0..1, 4..5]);
        assert!(fuzzy_match("zzq", "InvoiceService.kt").is_none());
        assert_eq!(fuzzy_match("", "x").unwrap().score, 0.);
    }

    #[test]
    fn prefers_early_word_start() {
        let a = fuzzy_match("rate", "RateTable").unwrap().score;
        let b = fuzzy_match("rate", "billing-rates").unwrap().score;
        let c = fuzzy_match("rate", "computeRate").unwrap().score;
        assert!(a > c && c > b, "later starts score lower: {a} {b} {c}");
        assert!(fuzzy_match("ra", "Rxa").unwrap().score > fuzzy_match("ra", "Rxxa").unwrap().score, "smaller gaps win");
    }

    #[test]
    fn byte_ranges_on_multibyte() {
        assert_eq!(fuzzy_match("e", "Export…").unwrap().ranges, vec![0..1]);
        assert_eq!(fuzzy_match("ü", "Grüße").unwrap().ranges, vec![2..4]);
    }
}
