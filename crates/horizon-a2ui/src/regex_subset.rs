// Ported from the A2UI project's reference regex subset (Apache-2.0, github.com/a2ui-project/a2ui).

//! A2UI regex dialect: parser, static safety guard, and backtracking matcher.
//!
//! The dialect is a portable subset of ECMAScript `Pattern` syntax evaluated in Unicode (`u`) mode with no other
//! flags. Matching runs over Unicode scalar values with search semantics, like `RegExp.prototype.test`.

use std::cmp::Ordering;
use std::fmt;

/// Patterns longer than this many code points are rejected with `PATTERN_TOO_LONG`.
pub const MAX_PATTERN_CODE_POINTS: usize = 256;
/// Values longer than this many code points never match.
pub const MAX_VALUE_CODE_POINTS: usize = 4096;

const MAX_QUANTIFIER_BOUND: u64 = 65535;
const MAX_CODE_POINT: u32 = 0x10FFFF;
const SURROGATE_START: u32 = 0xD800;
const SURROGATE_END: u32 = 0xDFFF;

const UNSUPPORTED_SYNTAX: &str = "UNSUPPORTED_SYNTAX";
const PATTERN_TOO_LONG: &str = "PATTERN_TOO_LONG";
const NESTED_QUANTIFIER: &str = "NESTED_QUANTIFIER";
const OVERLAPPING_ALTERNATION: &str = "OVERLAPPING_ALTERNATION";
const ADJACENT_OVERLAP: &str = "ADJACENT_OVERLAP";

/// Rejection of a pattern by the parser or the static safety guard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegexError {
    /// One of `UNSUPPORTED_SYNTAX`, `PATTERN_TOO_LONG`, `NESTED_QUANTIFIER`, `OVERLAPPING_ALTERNATION`,
    /// `ADJACENT_OVERLAP`.
    pub code: &'static str,
    /// Human-readable description; always contains `code`.
    pub message: String,
}

impl RegexError {
    fn new(code: &'static str, detail: &str) -> Self {
        Self { code, message: format!("Invalid or unsafe regex pattern ({code}): {detail}") }
    }
}

impl fmt::Display for RegexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RegexError {}

/// Parses and safety-checks `pattern`, then tests `value` with search semantics.
///
/// Pattern errors take precedence; a value over [`MAX_VALUE_CODE_POINTS`] then yields `Ok(false)`.
pub fn regex_test(pattern: &str, value: &str) -> Result<bool, RegexError> {
    Ok(Regex::new(pattern)?.is_match(value))
}

/// A parsed, safety-checked, and compiled A2UI regex pattern.
#[derive(Debug)]
pub struct Regex {
    program: Vec<Inst>,
    registers: usize,
}

impl Regex {
    /// Parses `pattern` and applies the static safety check.
    pub fn new(pattern: &str) -> Result<Self, RegexError> {
        let tree = analyze(pattern)?;
        let mut compiler = Compiler { program: Vec::new(), registers: 0 };
        compiler.emit(&tree);
        compiler.program.push(Inst::Match);
        Ok(Self { program: compiler.program, registers: compiler.registers })
    }

    /// Returns whether the pattern matches anywhere in `value`; values over [`MAX_VALUE_CODE_POINTS`] never match.
    pub fn is_match(&self, value: &str) -> bool {
        if value.chars().count() > MAX_VALUE_CODE_POINTS {
            return false;
        }
        let text: Vec<char> = value.chars().collect();
        let mut regs = vec![0; self.registers];
        let mut stack = Vec::new();
        (0..=text.len()).any(|start| self.run(0, start, &text, &mut regs, &mut stack))
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Code-point ranges
// ---------------------------------------------------------------------------------------------------------------------

/// Closed inclusive code-point interval `(start, end)`.
type CpRange = (u32, u32);

const DIGIT_RANGES: &[CpRange] = &[(0x30, 0x39)];
const WORD_RANGES: &[CpRange] = &[(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)];
const SPACE_RANGES: &[CpRange] = &[
    (0x09, 0x0D),
    (0x20, 0x20),
    (0xA0, 0xA0),
    (0x1680, 0x1680),
    (0x2000, 0x200A),
    (0x2028, 0x2029),
    (0x202F, 0x202F),
    (0x205F, 0x205F),
    (0x3000, 0x3000),
    (0xFEFF, 0xFEFF),
];
const LINE_TERMINATOR_RANGES: &[CpRange] = &[(0x0A, 0x0A), (0x0D, 0x0D), (0x2028, 0x2029)];

fn exclude_surrogates(r: CpRange, out: &mut Vec<CpRange>) {
    if r.0 > r.1 {
        return;
    }
    if r.1 < SURROGATE_START || r.0 > SURROGATE_END {
        out.push(r);
        return;
    }
    if r.0 < SURROGATE_START {
        out.push((r.0, SURROGATE_START - 1));
    }
    if r.1 > SURROGATE_END {
        out.push((SURROGATE_END + 1, r.1));
    }
}

/// Sorts, merges, and strips surrogates from intervals.
fn normalize_ranges(ranges: &[CpRange]) -> Vec<CpRange> {
    let mut split = Vec::with_capacity(ranges.len());
    for &r in ranges {
        exclude_surrogates(r, &mut split);
    }
    split.sort_unstable();
    let mut merged: Vec<CpRange> = Vec::with_capacity(split.len());
    for curr in split {
        match merged.last_mut() {
            Some(prev) if curr.0 <= prev.1 + 1 => prev.1 = prev.1.max(curr.1),
            _ => merged.push(curr),
        }
    }
    merged
}

/// Complement of `ranges` over all Unicode scalar values.
fn complement_ranges(ranges: &[CpRange]) -> Vec<CpRange> {
    let mut result = Vec::new();
    let mut cursor = 0;
    for r in normalize_ranges(ranges) {
        if r.0 > cursor {
            exclude_surrogates((cursor, r.0 - 1), &mut result);
        }
        cursor = r.1 + 1;
    }
    if cursor <= MAX_CODE_POINT {
        exclude_surrogates((cursor, MAX_CODE_POINT), &mut result);
    }
    result
}

/// Whether two normalized interval lists intersect.
fn ranges_overlap(a: &[CpRange], b: &[CpRange]) -> bool {
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].1 < b[j].0 {
            i += 1;
        } else if b[j].1 < a[i].0 {
            j += 1;
        } else {
            return true;
        }
    }
    false
}

fn ranges_contain(ranges: &[CpRange], cp: u32) -> bool {
    ranges
        .binary_search_by(|r| {
            if r.1 < cp {
                Ordering::Less
            } else if r.0 > cp {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

// ---------------------------------------------------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Anchor {
    Start,
    End,
    WordBoundary,
    NotWordBoundary,
}

#[derive(Debug)]
enum Node {
    Empty,
    CharSet(Vec<CpRange>),
    Group(Box<Node>),
    Lookahead { negated: bool, child: Box<Node> },
    Anchor(Anchor),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat { child: Box<Node>, min: u32, max: Option<u32>, lazy: bool },
}

type PResult<T> = Result<T, String>;

struct Scanner {
    cps: Vec<char>,
    pos: usize,
}

impl Scanner {
    fn eof(&self) -> bool {
        self.pos >= self.cps.len()
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.cps.get(self.pos + offset).copied()
    }

    fn next(&mut self) -> PResult<char> {
        let cp = self.peek(0).ok_or("Unexpected end of pattern")?;
        self.pos += 1;
        Ok(cp)
    }

    fn eat(&mut self, cp: char) -> bool {
        let hit = self.peek(0) == Some(cp);
        if hit {
            self.pos += 1;
        }
        hit
    }
}

enum Escape {
    Single(u32),
    Ranges(Vec<CpRange>),
    Anchor(Anchor),
}

fn is_syntax_char(cp: char) -> bool {
    matches!(cp, '^' | '$' | '\\' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '/')
}

fn class_escape(cp: char) -> Option<Vec<CpRange>> {
    Some(match cp {
        'd' => DIGIT_RANGES.to_vec(),
        'D' => complement_ranges(DIGIT_RANGES),
        'w' => WORD_RANGES.to_vec(),
        'W' => complement_ranges(WORD_RANGES),
        's' => SPACE_RANGES.to_vec(),
        'S' => complement_ranges(SPACE_RANGES),
        _ => return None,
    })
}

fn control_escape(cp: char) -> Option<u32> {
    Some(match cp {
        't' => 0x09,
        'n' => 0x0A,
        'v' => 0x0B,
        'f' => 0x0C,
        'r' => 0x0D,
        _ => return None,
    })
}

fn parse_fixed_hex(s: &mut Scanner, digits: usize) -> PResult<u32> {
    let mut value = 0;
    for _ in 0..digits {
        let hv = s.peek(0).and_then(|c| c.to_digit(16)).ok_or("Invalid hexadecimal escape")?;
        s.pos += 1;
        value = (value << 4) | hv;
    }
    Ok(value)
}

fn reject_if_surrogate(cp: u32) -> PResult<u32> {
    if (SURROGATE_START..=SURROGATE_END).contains(&cp) {
        return Err("Surrogate code point escape is not supported".into());
    }
    Ok(cp)
}

fn parse_braced_hex(s: &mut Scanner) -> PResult<u32> {
    let (mut value, mut count) = (0u32, 0);
    while let Some(c) = s.peek(0)
        && c != '}'
    {
        let hv = c.to_digit(16).ok_or("Invalid braced Unicode escape")?;
        s.pos += 1;
        value = value * 16 + hv;
        count += 1;
        if value > MAX_CODE_POINT {
            return Err("Unicode escape exceeds U+10FFFF".into());
        }
    }
    if count == 0 || !s.eat('}') {
        return Err("Malformed braced Unicode escape".into());
    }
    reject_if_surrogate(value)
}

fn parse_unicode_escape(s: &mut Scanner) -> PResult<u32> {
    if !s.eat('{') {
        return reject_if_surrogate(parse_fixed_hex(s, 4)?);
    }
    parse_braced_hex(s)
}

fn parse_numeric_or_hex_escape(s: &mut Scanner, cp: char) -> PResult<Option<u32>> {
    match cp {
        '0' if s.peek(0).is_some_and(|c| c.is_ascii_digit()) => Err("Octal escape is not supported".into()),
        '0' => Ok(Some(0)),
        '1'..='9' => Err("Backreference or octal escape is not supported".into()),
        'x' => parse_fixed_hex(s, 2).map(Some),
        'u' => parse_unicode_escape(s).map(Some),
        _ => Ok(None),
    }
}

fn parse_escape(s: &mut Scanner, in_class: bool) -> PResult<Escape> {
    let cp = s.peek(0).ok_or("Trailing backslash in pattern")?;
    s.pos += 1;
    match cp {
        'b' if in_class => return Ok(Escape::Single(0x08)),
        'b' => return Ok(Escape::Anchor(Anchor::WordBoundary)),
        'B' if in_class => return Err("\\B is not supported inside a character class".into()),
        'B' => return Ok(Escape::Anchor(Anchor::NotWordBoundary)),
        _ => {}
    }
    if let Some(ranges) = class_escape(cp) {
        return Ok(Escape::Ranges(ranges));
    }
    if let Some(control) = control_escape(cp) {
        return Ok(Escape::Single(control));
    }
    if let Some(value) = parse_numeric_or_hex_escape(s, cp)? {
        return Ok(Escape::Single(value));
    }
    if is_syntax_char(cp) || (in_class && cp == '-') {
        return Ok(Escape::Single(cp as u32));
    }
    Err("Unsupported escape sequence".into())
}

/// Parses one class atom: its single code point (if any) and its ranges.
fn parse_class_atom(s: &mut Scanner) -> PResult<(Option<u32>, Vec<CpRange>)> {
    match s.peek(0) {
        Some('\\') => {
            s.pos += 1;
            match parse_escape(s, true)? {
                Escape::Single(cp) => Ok((Some(cp), vec![(cp, cp)])),
                Escape::Ranges(ranges) => Ok((None, ranges)),
                Escape::Anchor(_) => unreachable!("anchors are rejected inside classes"),
            }
        }
        Some('[') => Err("Nested character class is not supported".into()),
        Some('&') if s.peek(1) == Some('&') => Err("Character class intersection is not supported".into()),
        _ => {
            let lit = s.next()? as u32;
            Ok((Some(lit), vec![(lit, lit)]))
        }
    }
}

fn parse_class_item(s: &mut Scanner) -> PResult<Vec<CpRange>> {
    let (first_single, first_ranges) = parse_class_atom(s)?;
    if s.peek(0) != Some('-') || s.peek(1) == Some(']') {
        return Ok(first_ranges);
    }
    s.pos += 1;
    if s.peek(0) == Some('-') {
        return Err("Character class subtraction is not supported".into());
    }
    let (second_single, _) = parse_class_atom(s)?;
    let (Some(lo), Some(hi)) = (first_single, second_single) else {
        return Err("Character class escape cannot form a range".into());
    };
    if lo > hi {
        return Err("Character class range out of order".into());
    }
    Ok(vec![(lo, hi)])
}

fn parse_class(s: &mut Scanner) -> PResult<Node> {
    let negated = s.eat('^');
    let mut ranges = Vec::new();
    while !s.eof() && s.peek(0) != Some(']') {
        ranges.extend(parse_class_item(s)?);
    }
    if !s.eat(']') {
        return Err("Unclosed character class".into());
    }
    if ranges.is_empty() {
        return Err("Empty character class".into());
    }
    let normalized = normalize_ranges(&ranges);
    Ok(Node::CharSet(if negated { complement_ranges(&normalized) } else { normalized }))
}

fn parse_decimal_int(s: &mut Scanner) -> Option<u64> {
    let mut value: Option<u64> = None;
    while let Some(d) = s.peek(0).and_then(|c| c.to_digit(10)) {
        s.pos += 1;
        value = Some(value.unwrap_or(0).saturating_mul(10).saturating_add(u64::from(d)));
    }
    value
}

fn parse_braced_bounds(s: &mut Scanner) -> PResult<(u32, Option<u32>)> {
    const MALFORMED: &str = "Malformed brace quantifier";
    let min = parse_decimal_int(s).ok_or(MALFORMED)?;
    if min > MAX_QUANTIFIER_BOUND {
        return Err(format!("Quantifier lower bound {min} exceeds {MAX_QUANTIFIER_BOUND}"));
    }
    let min = min as u32;
    if s.eat('}') {
        return Ok((min, Some(min)));
    }
    if !s.eat(',') {
        return Err(MALFORMED.into());
    }
    if s.eat('}') {
        return Ok((min, None));
    }
    let Some(max) = parse_decimal_int(s).filter(|_| s.eat('}')) else {
        return Err(MALFORMED.into());
    };
    if max > MAX_QUANTIFIER_BOUND {
        return Err(format!("Quantifier upper bound {max} exceeds {MAX_QUANTIFIER_BOUND}"));
    }
    let max = max as u32;
    if max < min {
        return Err("Quantifier minimum exceeds maximum".into());
    }
    Ok((min, Some(max)))
}

fn is_quantifier_start(cp: Option<char>) -> bool {
    matches!(cp, Some('*' | '+' | '?' | '{'))
}

fn parse_quantifier(s: &mut Scanner, child: Node) -> PResult<Node> {
    let (min, max) = match s.next()? {
        '*' => (0, None),
        '+' => (1, None),
        '?' => (0, Some(1)),
        _ => parse_braced_bounds(s)?,
    };
    let lazy = s.eat('?');
    if is_quantifier_start(s.peek(0)) {
        return Err("Possessive or chained quantifiers are not supported".into());
    }
    Ok(Node::Repeat { child: Box::new(child), min, max, lazy })
}

fn parse_group(s: &mut Scanner) -> PResult<Node> {
    if !s.eat('?') {
        let body = parse_disjunction(s)?;
        if !s.eat(')') {
            return Err("Unclosed group".into());
        }
        return Ok(Node::Group(Box::new(body)));
    }
    let modifier = match s.peek(0) {
        Some(m @ (':' | '=' | '!')) => m,
        _ => return Err("Unsupported group extension".into()),
    };
    s.pos += 1;
    let body = Box::new(parse_disjunction(s)?);
    if !s.eat(')') {
        return Err("Unclosed group".into());
    }
    Ok(match modifier {
        ':' => Node::Group(body),
        _ => Node::Lookahead { negated: modifier == '!', child: body },
    })
}

fn parse_atom(s: &mut Scanner) -> PResult<Node> {
    Ok(match s.next()? {
        '^' => Node::Anchor(Anchor::Start),
        '$' => Node::Anchor(Anchor::End),
        '.' => Node::CharSet(complement_ranges(LINE_TERMINATOR_RANGES)),
        '[' => parse_class(s)?,
        '(' => parse_group(s)?,
        '\\' => match parse_escape(s, false)? {
            Escape::Anchor(anchor) => Node::Anchor(anchor),
            Escape::Ranges(ranges) => Node::CharSet(ranges),
            Escape::Single(cp) => Node::CharSet(vec![(cp, cp)]),
        },
        '{' | '}' | ']' => return Err("Unescaped brace or bracket is not supported".into()),
        '*' | '+' | '?' => return Err("Nothing to repeat".into()),
        cp => Node::CharSet(vec![(cp as u32, cp as u32)]),
    })
}

fn parse_term(s: &mut Scanner) -> PResult<Node> {
    let atom = parse_atom(s)?;
    if !is_quantifier_start(s.peek(0)) {
        return Ok(atom);
    }
    if matches!(atom, Node::Anchor(_) | Node::Lookahead { .. }) {
        return Err("Quantifier on an assertion is not supported".into());
    }
    parse_quantifier(s, atom)
}

fn parse_alternative(s: &mut Scanner) -> PResult<Node> {
    let mut items = Vec::new();
    while !s.eof() && !matches!(s.peek(0), Some('|' | ')')) {
        items.push(parse_term(s)?);
    }
    Ok(match items.len() {
        0 => Node::Empty,
        1 => items.pop().unwrap_or(Node::Empty),
        _ => Node::Concat(items),
    })
}

fn parse_disjunction(s: &mut Scanner) -> PResult<Node> {
    let mut branches = vec![parse_alternative(s)?];
    while s.eat('|') {
        branches.push(parse_alternative(s)?);
    }
    Ok(if branches.len() == 1 { branches.pop().unwrap_or(Node::Empty) } else { Node::Alt(branches) })
}

fn parse_regex_subset(pattern: &str) -> PResult<Node> {
    let mut s = Scanner { cps: pattern.chars().collect(), pos: 0 };
    let tree = parse_disjunction(&mut s)?;
    if !s.eof() {
        return Err("Unmatched closing parenthesis".into());
    }
    Ok(tree)
}

// ---------------------------------------------------------------------------------------------------------------------
// Static safety analysis
// ---------------------------------------------------------------------------------------------------------------------

/// Strips outer group wrappers.
fn unwrap(node: &Node) -> &Node {
    let mut curr = node;
    while let Node::Group(child) = curr {
        curr = child;
    }
    curr
}

fn children_of(node: &Node) -> &[Node] {
    match node {
        Node::Group(child) | Node::Lookahead { child, .. } | Node::Repeat { child, .. } => std::slice::from_ref(child),
        Node::Concat(items) | Node::Alt(items) => items,
        Node::Empty | Node::CharSet(_) | Node::Anchor(_) => &[],
    }
}

/// Whether `node` can match the empty string.
fn nullable(node: &Node) -> bool {
    match node {
        Node::Empty | Node::Anchor(_) | Node::Lookahead { .. } => true,
        Node::CharSet(_) => false,
        Node::Repeat { min: 0, .. } => true,
        Node::Alt(branches) => branches.iter().any(nullable),
        _ => children_of(node).iter().all(nullable),
    }
}

/// Code points that can start a non-empty match of `node`.
fn first(node: &Node) -> Vec<CpRange> {
    match node {
        Node::CharSet(ranges) => ranges.clone(),
        Node::Group(child) => first(child),
        Node::Repeat { max: Some(0), .. } => Vec::new(),
        Node::Repeat { child, .. } => first(child),
        Node::Alt(branches) => normalize_ranges(&branches.iter().flat_map(first).collect::<Vec<_>>()),
        Node::Concat(items) => {
            let mut acc = Vec::new();
            for item in items {
                acc.extend(first(item));
                if !nullable(item) {
                    break;
                }
            }
            normalize_ranges(&acc)
        }
        Node::Empty | Node::Anchor(_) | Node::Lookahead { .. } => Vec::new(),
    }
}

/// Union of all character sets consumed by `node` outside lookaheads.
fn chars(node: &Node) -> Vec<CpRange> {
    let children: &[Node] = match node {
        Node::CharSet(ranges) => return ranges.clone(),
        Node::Group(child) => std::slice::from_ref(child),
        Node::Repeat { max: Some(0), .. } => &[],
        Node::Repeat { child, .. } => std::slice::from_ref(child),
        Node::Concat(items) | Node::Alt(items) => items,
        Node::Empty | Node::Anchor(_) | Node::Lookahead { .. } => &[],
    };
    if children.is_empty() {
        return Vec::new();
    }
    normalize_ranges(&children.iter().flat_map(chars).collect::<Vec<_>>())
}

/// Whether `node` or any descendant is an unbounded quantifier.
fn has_unbounded(node: &Node) -> bool {
    matches!(node, Node::Repeat { max: None, .. }) || children_of(node).iter().any(has_unbounded)
}

/// Rule 2: a quantifier with upper bound above 1 over a subexpression containing an unbounded quantifier.
fn has_nested_quantifier(node: &Node) -> bool {
    if let Node::Repeat { child, max, .. } = node
        && max.is_none_or(|m| m > 1)
        && has_unbounded(child)
    {
        return true;
    }
    children_of(node).iter().any(has_nested_quantifier)
}

fn branches_overlap(branches: &[Node]) -> bool {
    let first_sets: Vec<_> = branches.iter().map(|b| first(unwrap(b))).collect();
    first_sets.iter().enumerate().any(|(i, left)| first_sets[i + 1..].iter().any(|right| ranges_overlap(left, right)))
}

/// Rule 3: an unbounded quantifier over an alternation whose branches share a first character.
fn has_overlapping_alternation(node: &Node) -> bool {
    if let Node::Repeat { child, max: None, .. } = node
        && let Node::Alt(branches) = unwrap(child)
        && branches_overlap(branches)
    {
        return true;
    }
    children_of(node).iter().any(has_overlapping_alternation)
}

fn follows_with_overlapping_unbounded(x_chars: &[CpRange], tail: &[Node]) -> bool {
    for item in tail {
        if let Node::Repeat { child, max: None, .. } = unwrap(item)
            && ranges_overlap(x_chars, &chars(child))
        {
            return true;
        }
        if !nullable(item) {
            break;
        }
    }
    false
}

fn concat_has_adjacent_overlap(items: &[Node]) -> bool {
    items.iter().enumerate().any(|(i, item)| match unwrap(item) {
        Node::Repeat { child, max: None, .. } => follows_with_overlapping_unbounded(&chars(child), &items[i + 1..]),
        _ => false,
    })
}

/// Rule 4: overlapping unbounded atoms adjacent in a concatenation, separated only by nullable items.
fn has_adjacent_overlap(node: &Node) -> bool {
    if let Node::Concat(items) = node
        && concat_has_adjacent_overlap(items)
    {
        return true;
    }
    children_of(node).iter().any(has_adjacent_overlap)
}

/// Applies safety rules 2-4 to a parsed tree, returning the first rejection code.
fn check_regex_safety(tree: &Node) -> Option<&'static str> {
    if has_nested_quantifier(tree) {
        Some(NESTED_QUANTIFIER)
    } else if has_overlapping_alternation(tree) {
        Some(OVERLAPPING_ALTERNATION)
    } else if has_adjacent_overlap(tree) {
        Some(ADJACENT_OVERLAP)
    } else {
        None
    }
}

/// Length check, parse, then safety check.
fn analyze(pattern: &str) -> Result<Node, RegexError> {
    if pattern.chars().count() > MAX_PATTERN_CODE_POINTS {
        let detail = format!("Pattern exceeds maximum length of {MAX_PATTERN_CODE_POINTS} code points");
        return Err(RegexError::new(PATTERN_TOO_LONG, &detail));
    }
    let tree = parse_regex_subset(pattern).map_err(|detail| RegexError::new(UNSUPPORTED_SYNTAX, &detail))?;
    if let Some(code) = check_regex_safety(&tree) {
        return Err(RegexError::new(code, &format!("Unsafe regex pattern ({code})")));
    }
    Ok(tree)
}

// ---------------------------------------------------------------------------------------------------------------------
// Backtracking matcher
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Debug)]
enum Inst {
    /// Consumes one code point from the set.
    Char(Vec<CpRange>),
    Assert(Anchor),
    /// Tries `first`, backtracking to `second`.
    Split {
        first: usize,
        second: usize,
    },
    Jmp(usize),
    /// Atomically runs the body at `pc + 1` (terminated by `Match`), then continues at `next`.
    Look {
        negated: bool,
        next: usize,
    },
    /// Resets a repeat's iteration counter.
    RepeatInit {
        counter: usize,
    },
    /// Decides between another iteration (`pc + 1`) and `exit`.
    RepeatCheck {
        counter: usize,
        min: usize,
        max: Option<usize>,
        lazy: bool,
        exit: usize,
    },
    /// Records the iteration start position.
    IterStart {
        mark: usize,
    },
    /// Rejects empty iterations past `min`, bumps the counter, and loops back to `check`.
    IterEnd {
        counter: usize,
        mark: usize,
        min: usize,
        check: usize,
    },
    Match,
}

enum Frame {
    Branch { pc: usize, pos: usize },
    Restore { reg: usize, value: usize },
}

struct Compiler {
    program: Vec<Inst>,
    registers: usize,
}

impl Compiler {
    fn push(&mut self, inst: Inst) -> usize {
        self.program.push(inst);
        self.program.len() - 1
    }

    fn emit(&mut self, node: &Node) {
        match node {
            Node::Empty => {}
            Node::CharSet(ranges) => {
                self.push(Inst::Char(ranges.clone()));
            }
            Node::Anchor(anchor) => {
                self.push(Inst::Assert(*anchor));
            }
            Node::Group(child) => self.emit(child),
            Node::Concat(items) => items.iter().for_each(|item| self.emit(item)),
            Node::Lookahead { negated, child } => {
                let look = self.push(Inst::Match);
                self.emit(child);
                self.push(Inst::Match);
                self.program[look] = Inst::Look { negated: *negated, next: self.program.len() };
            }
            Node::Alt(branches) => {
                let mut jumps = Vec::with_capacity(branches.len());
                for (i, branch) in branches.iter().enumerate() {
                    if i + 1 == branches.len() {
                        self.emit(branch);
                        break;
                    }
                    let split = self.push(Inst::Match);
                    self.emit(branch);
                    jumps.push(self.push(Inst::Match));
                    self.program[split] = Inst::Split { first: split + 1, second: self.program.len() };
                }
                let end = self.program.len();
                for jump in jumps {
                    self.program[jump] = Inst::Jmp(end);
                }
            }
            Node::Repeat { child, min, max, lazy } => {
                let (counter, mark) = (self.registers, self.registers + 1);
                self.registers += 2;
                let (min, max) = (*min as usize, max.map(|m| m as usize));
                self.push(Inst::RepeatInit { counter });
                let check = self.push(Inst::Match);
                self.push(Inst::IterStart { mark });
                self.emit(child);
                self.push(Inst::IterEnd { counter, mark, min, check });
                self.program[check] = Inst::RepeatCheck { counter, min, max, lazy: *lazy, exit: self.program.len() };
            }
        }
    }
}

fn is_word_at(text: &[char], pos: usize) -> bool {
    text.get(pos).is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
}

/// ASCII word boundary between `pos - 1` and `pos`.
fn is_boundary(text: &[char], pos: usize) -> bool {
    (pos > 0 && is_word_at(text, pos - 1)) != is_word_at(text, pos)
}

fn set_reg(regs: &mut [usize], stack: &mut Vec<Frame>, reg: usize, value: usize) {
    stack.push(Frame::Restore { reg, value: regs[reg] });
    regs[reg] = value;
}

impl Regex {
    /// Runs the program from `pc` at `pos` until `Match`; `stack` is scratch space left empty on return.
    fn run(&self, mut pc: usize, mut pos: usize, text: &[char], regs: &mut [usize], stack: &mut Vec<Frame>) -> bool {
        let base = stack.len();
        loop {
            let ok = match &self.program[pc] {
                Inst::Char(ranges) => {
                    let hit = text.get(pos).is_some_and(|&c| ranges_contain(ranges, c as u32));
                    pos += 1;
                    pc += 1;
                    hit
                }
                Inst::Assert(anchor) => {
                    pc += 1;
                    match anchor {
                        Anchor::Start => pos == 0,
                        Anchor::End => pos == text.len(),
                        Anchor::WordBoundary => is_boundary(text, pos),
                        Anchor::NotWordBoundary => !is_boundary(text, pos),
                    }
                }
                &Inst::Split { first, second } => {
                    stack.push(Frame::Branch { pc: second, pos });
                    pc = first;
                    true
                }
                &Inst::Jmp(target) => {
                    pc = target;
                    true
                }
                &Inst::Look { negated, next } => {
                    let found = self.run(pc + 1, pos, text, regs, stack);
                    pc = next;
                    found != negated
                }
                &Inst::RepeatInit { counter } => {
                    set_reg(regs, stack, counter, 0);
                    pc += 1;
                    true
                }
                &Inst::RepeatCheck { counter, min, max, lazy, exit } => {
                    let n = regs[counter];
                    if n < min {
                        pc += 1;
                    } else if max.is_some_and(|m| n >= m) {
                        pc = exit;
                    } else if lazy {
                        stack.push(Frame::Branch { pc: pc + 1, pos });
                        pc = exit;
                    } else {
                        stack.push(Frame::Branch { pc: exit, pos });
                        pc += 1;
                    }
                    true
                }
                &Inst::IterStart { mark } => {
                    set_reg(regs, stack, mark, pos);
                    pc += 1;
                    true
                }
                &Inst::IterEnd { counter, mark, min, check } => {
                    let n = regs[counter];
                    if n >= min && pos == regs[mark] {
                        false
                    } else {
                        set_reg(regs, stack, counter, n + 1);
                        pc = check;
                        true
                    }
                }
                Inst::Match => {
                    // Lookahead bodies are atomic: discard their remaining alternatives but keep register state.
                    stack.truncate(base);
                    return true;
                }
            };
            if ok {
                continue;
            }
            loop {
                if stack.len() == base {
                    return false;
                }
                match stack.pop() {
                    Some(Frame::Branch { pc: p, pos: q }) => {
                        pc = p;
                        pos = q;
                        break;
                    }
                    Some(Frame::Restore { reg, value }) => regs[reg] = value,
                    None => return false,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(pattern: &str) -> Option<&'static str> {
        match Regex::new(pattern) {
            Ok(_) => None,
            Err(err) => {
                assert!(err.message.contains(err.code), "{err}");
                assert_eq!(err.to_string(), err.message);
                Some(err.code)
            }
        }
    }

    fn matches(pattern: &str, value: &str) -> bool {
        regex_test(pattern, value).unwrap_or_else(|err| panic!("{pattern:?}: {err}"))
    }

    #[test]
    fn constants() {
        assert_eq!(MAX_PATTERN_CODE_POINTS, 256);
        assert_eq!(MAX_VALUE_CODE_POINTS, 4096);
    }

    #[test]
    fn grammar_acceptance() {
        for pattern in [
            "",
            "abc",
            r"^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}$",
            r"^(?:cat|dog)s?$",
            r"^(?=.*[A-Z])(?=.*\d)[A-Za-z\d]{8,}$",
            r"^(?!.*\s).+$",
            r"^\d{3}-\d{4}$",
            r"^[\x20-\x7E\u00A0-\u00FF]+$",
            r"^\u{1F600}+$",
            r"\bword\b",
            r"\Binner\B",
            r"[\b]",
            r"\0",
            r"[\0-\x1F]",
            r"[-a-z]",
            r"[a-z-]",
            r"[^0-9]",
            r"a*?b+?c??d{1,3}?e{2,}?",
            r"\t\n\v\f\r",
            r"\^\$\\\.\*\+\?\(\)\[\]\{\}\|\/",
            r"[\-]",
        ] {
            assert_eq!(code(pattern), None, "{pattern:?}");
        }
    }

    #[test]
    fn unsupported_syntax_rejections() {
        for pattern in [
            r"(a)\1",
            r"(a)(b)\2",
            r"\k<id>",
            r"(?<=a)b",
            r"(?<!a)b",
            r"(?<id>\w+)",
            r"(?i)abc",
            r"(?m)^abc$",
            r"\p{L}",
            r"\P{N}",
            r"\cA",
            r"\01",
            r"\1",
            r"\a",
            r"\-",
            r"[a&&b]",
            r"[a--b]",
            r"[[a-z]]",
            r"[\B]",
            r"a{",
            r"a{invalid}",
            r"a{1,x}",
            r"{",
            r"}",
            r"]",
            r"^*",
            r"$+",
            r"\b?",
            r"(?=a)+",
            r"(?!a)*",
            r"a++",
            r"a*+",
            r"\uD800",
            r"\u{DFFF}",
        ] {
            assert_eq!(code(pattern), Some(UNSUPPORTED_SYNTAX), "{pattern:?}");
        }
    }

    #[test]
    fn syntax_rejections() {
        for pattern in [
            "[invalid(",
            "(unclosed",
            "(?:unclosed",
            "abc)",
            "[z-a]",
            r"[\d-z]",
            "a{5,2}",
            "*abc",
            "+abc",
            "?abc",
            "abc\\",
            r"\xGG",
            r"\u123G",
            r"\u{}",
            r"\u{110000}",
            "a{65536}",
            "a{0,65536}",
            "[a-",
            "[^]",
        ] {
            assert!(parse_regex_subset(pattern).is_err(), "{pattern:?}");
            assert_eq!(code(pattern), Some(UNSUPPORTED_SYNTAX), "{pattern:?}");
        }
    }

    #[test]
    fn rule_1_pattern_too_long() {
        assert_eq!(code(&"a".repeat(256)), None);
        assert_eq!(code(&"a".repeat(257)), Some(PATTERN_TOO_LONG));
        assert_eq!(code(&"😀".repeat(256)), None);
        assert_eq!(code(&"😀".repeat(257)), Some(PATTERN_TOO_LONG));
        // Length is checked before parsing.
        assert_eq!(code(&format!("{}(", "a".repeat(256))), Some(PATTERN_TOO_LONG));
    }

    #[test]
    fn rule_2_nested_quantifier() {
        let rejected = ["(a+)+", "(a*)*", "(a+)*", "(a*){2,5}", "(?:a+){2}", "([a-z]*)*", "(a|b+)+", "((?:a+))+"];
        for pattern in rejected.into_iter().chain([r"(\d+){2,}"]) {
            assert_eq!(code(pattern), Some(NESTED_QUANTIFIER), "{pattern:?}");
        }
        for pattern in ["(?:ab+)?c", "(a+){0,1}", r"(\d{1,3}){1,4}", "(a{1,2})+"] {
            assert_eq!(code(pattern), None, "{pattern:?}");
        }
    }

    #[test]
    fn rule_3_overlapping_alternation() {
        for pattern in ["(a|ab)+", "(a|ab)*c", r"(\d|[0-5])+", r"(\w|\d)+", "([a-m]|[g-z])*"] {
            assert_eq!(code(pattern), Some(OVERLAPPING_ALTERNATION), "{pattern:?}");
        }
        for pattern in ["(a|b)*c", "(cat|dog)+", "(a|ab)", "(a|ab)?", r"(\d|[a-f])+"] {
            assert_eq!(code(pattern), None, "{pattern:?}");
        }
    }

    #[test]
    fn rule_4_adjacent_overlap() {
        let rejected = [r"\d+\d+", ".*.*", r"\d+\s*\d+", r"\w+\d+", "a+a+", ".*a*.*", r"\s*.*", r"(\d+)(\d+)"];
        for pattern in rejected.into_iter().chain([r"\d+\b\d+"]) {
            assert_eq!(code(pattern), Some(ADJACENT_OVERLAP), "{pattern:?}");
        }
        for pattern in [r"\w+\s+\w+", r"^[a-z]+@[a-z]+\.com$", r"^(?=.*\d).{8,}$", r"\d+-\d+", r"[a-z]+\d+"] {
            assert_eq!(code(pattern), None, "{pattern:?}");
        }
    }

    #[test]
    fn analysis_helpers() {
        let tree = parse_regex_subset(r"((?:a?b)+)(?=\d+)").unwrap();
        assert!(!nullable(&tree));
        assert_eq!(first(&tree), vec![(0x61, 0x62)]);
        assert_eq!(chars(&tree), vec![(0x61, 0x62)]);
        assert!(has_unbounded(&tree));

        let grouped = parse_regex_subset("(((a)))").unwrap();
        assert!(matches!(unwrap(&grouped), Node::CharSet(_)));
        assert_eq!(check_regex_safety(&grouped), None);

        let merged = normalize_ranges(&[(10, 5), (0xD7FE, 0xE001), (1, 3), (4, 6)]);
        assert_eq!(merged, vec![(1, 6), (0xD7FE, 0xD7FF), (0xE000, 0xE001)]);
        assert!(complement_ranges(&[(0, 0x10FFFF)]).is_empty());
        assert!(ranges_overlap(&[(1, 5)], &[(5, 9)]));
        assert!(!ranges_overlap(&[(1, 4)], &[(5, 9)]));
    }

    #[test]
    fn matching_semantics() {
        assert!(!matches(r"^abc$", "abc\n"));
        assert!(!matches(r"^\d+$", "١٢٣"));
        assert!(!matches(r"^\w+$", "café"));
        assert!(!matches(r"\b", "é"));
        assert!(matches(r"\B", "é"));
        assert!(matches(r"^.$", "😀"));
        assert!(matches(r"^\u{1F600}+$", "😀😀"));
    }

    #[test]
    fn value_cap() {
        assert!(matches(r"^a+$", &"a".repeat(4096)));
        assert!(!matches(r"^a+$", &"a".repeat(4097)));
        assert!(matches(r"^😀+$", &"😀".repeat(4096)));
        assert!(!matches(r"^😀+$", &"😀".repeat(4097)));
        // Pattern errors win over the value cap.
        assert_eq!(regex_test("(a+)+", &"a".repeat(4097)).map_err(|e| e.code), Err(NESTED_QUANTIFIER));
    }

    #[test]
    fn conformance_functions_yaml() {
        let ok: &[(&str, &str, bool)] = &[
            ("^[0-9]+$", "12345", true),
            ("^[0-9]+$", "abc", false),
            ("^abc$", "abc\n", false),
            ("^\\d+$", "١٢٣", false),
            ("^\\w+$", "café", false),
            ("^a.b$", "a\nb", false),
            ("^abc$", "ABC", false),
            ("\\b", "é", false),
            ("abc", "xxabcxx", true),
            ("^.$", "😀", true),
            ("^\\u{1F600}+$", "😀😀", true),
            ("(?:ab+)?c", "abbc", true),
            ("(a|b)*c", "abac", true),
            ("\\w+\\s+\\w+", "hello world", true),
            ("^[a-z]+@[a-z]+\\.com$", "ada@example.com", true),
            ("^(?=.*\\d).{8,}$", "secret42", true),
        ];
        for &(pattern, value, expected) in ok {
            assert_eq!(matches(pattern, value), expected, "{pattern:?} on {value:?}");
        }
        let a256 = "a".repeat(256);
        assert!(matches(&a256, &a256));
        assert!(matches("^a+$", &"a".repeat(4096)));
        assert!(!matches("^a+$", &"a".repeat(4097)));

        let err: &[(&str, &str, &str)] = &[
            ("[invalid(", "abc", UNSUPPORTED_SYNTAX),
            ("(a)\\1", "aa", UNSUPPORTED_SYNTAX),
            ("(?<=a)b", "ab", UNSUPPORTED_SYNTAX),
            ("(?<n>a)", "a", UNSUPPORTED_SYNTAX),
            ("(?i)a", "a", UNSUPPORTED_SYNTAX),
            ("\\p{L}", "a", UNSUPPORTED_SYNTAX),
            ("(a+)+$", "aaa", NESTED_QUANTIFIER),
            ("(a*){2,5}", "aaa", NESTED_QUANTIFIER),
            ("(a|ab)*c", "abc", OVERLAPPING_ALTERNATION),
            ("(\\d|[0-5])+", "123", OVERLAPPING_ALTERNATION),
            ("\\d+\\d+", "12", ADJACENT_OVERLAP),
            ("\\d+\\s*\\d+", "12", ADJACENT_OVERLAP),
        ];
        for &(pattern, value, expected) in err {
            let error = regex_test(pattern, value).expect_err(pattern);
            assert_eq!(error.code, expected, "{pattern:?}");
            assert!(error.message.contains(expected));
        }
        let error = regex_test(&"a".repeat(257), "a").unwrap_err();
        assert_eq!(error.code, PATTERN_TOO_LONG);
    }

    #[test]
    fn matcher_ecmascript_semantics() {
        let cases: &[(&str, &str, bool)] = &[
            ("", "", true),
            ("", "x", true),
            ("abc", "ab", false),
            ("^(?:cat|dog)s?$", "dogs", true),
            ("^(?:cat|dog)s?$", "cow", false),
            (r"^(?!.*\s).+$", "abc", true),
            (r"^(?!.*\s).+$", "a b", false),
            (r"^(?=a)a", "ab", true),
            (r"^(?=b)a", "ab", false),
            (r"^(?=.*[A-Z])(?=.*\d)[A-Za-z\d]{8,}$", "Passw0rdX", true),
            (r"^(?=.*[A-Z])(?=.*\d)[A-Za-z\d]{8,}$", "password1", false),
            (r"^\s$", "\u{2028}", true),
            (r"^\s$", "\u{FEFF}", true),
            (r"^\s$", "\u{85}", false),
            (r"^\S$", "x", true),
            (r"^.$", "\r", false),
            (r"^.$", "\u{2029}", false),
            (r"^.$", "\u{85}", true),
            (r"^\D\W$", "x-", true),
            ("[^0-9]", "5", false),
            ("[^0-9]", "x", true),
            (r"^[\x20-\x7E\u00A0-\u00FF]+$", "héllo", true),
            (r"^[\x20-\x7E\u00A0-\u00FF]+$", "日", false),
            (r"^\d{3}-\d{4}$", "555-1234", true),
            (r"^\d{3}-\d{4}$", "55-1234", false),
            (r"\bword\b", "a word.", true),
            (r"\bword\b", "swordfish", false),
            (r"\Binner\B", "winners", true),
            (r"\Binner\B", "inner", false),
            (r"^\b$", "", false),
            (r"^\B$", "", true),
            (r"[\b]", "\u{8}", true),
            (r"\0", "\0", true),
            (r"^\t\n\v\f\r$", "\t\n\u{B}\u{C}\r", true),
            (r"^\^\$\\\.\*\+\?\(\)\[\]\{\}\|\/$", r"^$\.*+?()[]{}|/", true),
            (r"^[\-]$", "-", true),
            (r"^[-a-z]+$", "a-z", true),
            ("^a+?$", "aaa", true),
            ("^a{2,3}?$", "aaa", true),
            ("^a{2,3}?$", "aaaa", false),
            ("^(?:ab){2}$", "abab", true),
            ("^(?:ab){2}$", "ab", false),
            ("^a{0}$", "", true),
            ("^(?:a?)*$", "aaa", true),
            ("^(?:a?)*$", "aab", false),
            ("^(?:a?){3,}$", "", true),
            ("^(?:(?=a))*a$", "a", true),
            ("^(?:a|b){1,65535}$", "abba", true),
            ("^(?:a{100}){3}$", &"a".repeat(300), true),
            ("^(?:a{100}){3}$", &"a".repeat(299), false),
            ("^(?:a|ab)(?:c|bcd)$", "abcd", true),
            ("^(?:a{1,2})+$", "aaaaa", true),
            ("^(?=(a+))a*b$", "aaab", true),
            ("^(?!(a+)b)a+c$", "aaac", true),
            ("ABC", "abc", false),
            (r"^\u{10FFFF}$", "\u{10FFFF}", true),
            (r"^[😀-😂]$", "😁", true),
        ];
        for &(pattern, value, expected) in cases {
            assert_eq!(matches(pattern, value), expected, "{pattern:?} on {value:?}");
        }
    }

    #[test]
    fn lazy_and_greedy_choose_alternatives() {
        assert!(matches("^a*?b$", "aaab"));
        assert!(matches("^(?:a|b)*?c$", "ababc"));
        assert!(!matches("^a??$", "aa"));
    }

    #[test]
    fn regex_is_reusable() {
        let re = Regex::new(r"^[a-z]+\d$").unwrap();
        assert!(re.is_match("abc1"));
        assert!(!re.is_match("abc"));
        assert!(re.is_match("z9"));
    }
}
