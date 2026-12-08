//! Tokens, the lexer and the statement splitter (lang-core `parser/tokens.ts`, `lexer.ts`, `statements.ts`).
//!
//! Offsets are byte offsets into the source. Every character the grammar reads is ASCII, so scanning bytes finds
//! the same tokens lang-core finds scanning UTF-16 code units.

use std::rc::Rc;

/// A token kind; literal kinds carry their value.
#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Newline,
    LParen,
    RParen,
    LBrack,
    RBrack,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Equals,
    True,
    False,
    Null,
    Eof,
    Str(Rc<str>),
    Num(f64),
    /// A lowercase identifier: a reference.
    Ident(String),
    /// A PascalCase identifier: a component or a reference.
    Type(String),
    /// `$name`, with the `$`.
    StateVar(String),
    Dot,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    EqEq,
    NotEq,
    Greater,
    Less,
    GreaterEq,
    LessEq,
    And,
    Or,
    Not,
    Question,
    /// `@name`, without the `@`.
    BuiltinCall(String),
}

/// A token and, for identifiers, newlines and the end, where it starts.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub t: Tok,
    pub start: Option<usize>,
}

fn tok(t: Tok) -> Token {
    Token { t, start: None }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The source as a flat token list, ending with `Eof` (lang-core `tokenize`).
pub fn tokenize(src: &str) -> Vec<Token> {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut tokens: Vec<Token> = Vec::new();
    let mut i = 0;
    while i < n {
        while i < n && matches!(bytes[i], b' ' | b'\t' | b'\r') {
            i += 1;
        }
        if i >= n {
            break;
        }
        let c = bytes[i];
        let next = bytes.get(i + 1).copied();
        let single = match c {
            b'\n' => {
                tokens.push(Token { t: Tok::Newline, start: Some(i) });
                i += 1;
                continue;
            }
            b'(' => Some(Tok::LParen),
            b')' => Some(Tok::RParen),
            b'[' => Some(Tok::LBrack),
            b']' => Some(Tok::RBrack),
            b'{' => Some(Tok::LBrace),
            b'}' => Some(Tok::RBrace),
            b',' => Some(Tok::Comma),
            b':' => Some(Tok::Colon),
            b'.' => Some(Tok::Dot),
            b'?' => Some(Tok::Question),
            b'+' => Some(Tok::Plus),
            b'*' => Some(Tok::Star),
            b'%' => Some(Tok::Percent),
            _ => None,
        };
        if let Some(t) = single {
            tokens.push(tok(t));
            i += 1;
            continue;
        }
        let pair = |a: Tok, b: Tok| if next == Some(b'=') { (a, 2) } else { (b, 1) };
        let two = match c {
            b'=' => Some(pair(Tok::EqEq, Tok::Equals)),
            b'!' => Some(pair(Tok::NotEq, Tok::Not)),
            b'>' => Some(pair(Tok::GreaterEq, Tok::Greater)),
            b'<' => Some(pair(Tok::LessEq, Tok::Less)),
            // A single `&` or `|` reads as the logical operator too.
            b'&' => Some((Tok::And, if next == Some(b'&') { 2 } else { 1 })),
            b'|' => Some((Tok::Or, if next == Some(b'|') { 2 } else { 1 })),
            _ => None,
        };
        if let Some((t, len)) = two {
            tokens.push(tok(t));
            i += len;
            continue;
        }
        // Line comment: `//` or `#` to the end of the line.
        if c == b'#' || (c == b'/' && next == Some(b'/')) {
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' {
            tokens.push(tok(Tok::Slash));
            i += 1;
            continue;
        }
        if c == b'"' {
            let start = i;
            i += 1;
            let mut closed = false;
            while i < n {
                if bytes[i] == b'\\' {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    closed = true;
                    break;
                } else {
                    i += 1;
                }
            }
            let end = i.min(n);
            let raw = &src[start..end];
            let quoted = if closed { raw.to_owned() } else { format!("{raw}\"") };
            let text = json_unquote(&quoted).unwrap_or_else(|| {
                // lang-core: JSON.parse failed (a bad escape mid-stream): the raw text without its quotes.
                let stripped = raw.strip_prefix('"').unwrap_or(raw);
                stripped.strip_suffix('"').unwrap_or(stripped).to_owned()
            });
            tokens.push(tok(Tok::Str(text.into())));
            continue;
        }
        if c == b'\'' {
            i += 1;
            let mut out = String::new();
            let mut run = i;
            while i < n {
                if bytes[i] == b'\\' {
                    out.push_str(&src[run..i]);
                    i += 1;
                    if i < n {
                        let ch = src[i..].chars().next().expect("char");
                        match ch {
                            '\'' => out.push('\''),
                            '\\' => out.push('\\'),
                            'n' => out.push('\n'),
                            't' => out.push('\t'),
                            other => out.push(other),
                        }
                        i += ch.len_utf8();
                    }
                    run = i;
                } else if bytes[i] == b'\'' {
                    out.push_str(&src[run..i]);
                    i += 1;
                    run = usize::MAX;
                    break;
                } else {
                    i += 1;
                }
            }
            if run != usize::MAX {
                out.push_str(&src[run.min(n)..n.min(i)]);
            }
            tokens.push(tok(Tok::Str(out.into())));
            continue;
        }
        if c == b'-' {
            let after_value = tokens.last().is_some_and(|prev| {
                matches!(
                    prev.t,
                    Tok::Num(_)
                        | Tok::Str(_)
                        | Tok::Ident(_)
                        | Tok::Type(_)
                        | Tok::RParen
                        | Tok::RBrack
                        | Tok::True
                        | Tok::False
                        | Tok::Null
                        | Tok::StateVar(_)
                        | Tok::BuiltinCall(_)
                )
            });
            if after_value || !next.is_some_and(|b| b.is_ascii_digit()) {
                tokens.push(tok(Tok::Minus));
                i += 1;
                continue;
            }
        }
        if c.is_ascii_digit() || (c == b'-' && next.is_some_and(|b| b.is_ascii_digit())) {
            let start = i;
            if bytes[i] == b'-' {
                i += 1;
            }
            while i < n && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < n && bytes[i] == b'.' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
                i += 1;
                while i < n && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < n && (bytes[i] == b'e' || bytes[i] == b'E') {
                i += 1;
                if i < n && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                while i < n && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            tokens.push(tok(Tok::Num(src[start..i].parse().unwrap_or(f64::NAN))));
            continue;
        }
        if c == b'$' && next.is_some_and(is_ident_start) {
            let start = i;
            i += 1;
            while i < n && is_ident(bytes[i]) {
                i += 1;
            }
            tokens.push(Token { t: Tok::StateVar(src[start..i].to_owned()), start: Some(start) });
            continue;
        }
        if is_ident_start(c) {
            let start = i;
            while i < n && is_ident(bytes[i]) {
                i += 1;
            }
            let word = &src[start..i];
            let t = match word {
                "true" => Tok::True,
                "false" => Tok::False,
                "null" => Tok::Null,
                _ if c.is_ascii_uppercase() => Tok::Type(word.to_owned()),
                _ => Tok::Ident(word.to_owned()),
            };
            let start = matches!(t, Tok::Type(_) | Tok::Ident(_)).then_some(start);
            tokens.push(Token { t, start });
            continue;
        }
        if c == b'@' && next.is_some_and(is_ident_start) {
            i += 1;
            let start = i;
            while i < n && is_ident(bytes[i]) {
                i += 1;
            }
            tokens.push(tok(Tok::BuiltinCall(src[start..i].to_owned())));
            continue;
        }
        // Any other character (an emoji): skipped whole.
        i += src[i..].chars().next().map_or(1, char::len_utf8);
    }
    tokens.push(Token { t: Tok::Eof, start: Some(n) });
    tokens
}

/// `JSON.parse` of a `"..."` literal; `None` where JSON rejects it (a bad escape, a raw control character).
fn json_unquote(raw: &str) -> Option<String> {
    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    let mut pending_high: Option<u16> = None;
    let flush = |out: &mut String, pending: &mut Option<u16>| {
        if pending.take().is_some() {
            out.push('\u{fffd}');
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => return None,
            '\u{0}'..='\u{1f}' => return None,
            '\\' => {
                let e = chars.next()?;
                let simple = match e {
                    '"' => Some('"'),
                    '\\' => Some('\\'),
                    '/' => Some('/'),
                    'b' => Some('\u{8}'),
                    'f' => Some('\u{c}'),
                    'n' => Some('\n'),
                    'r' => Some('\r'),
                    't' => Some('\t'),
                    'u' => None,
                    _ => return None,
                };
                if let Some(s) = simple {
                    flush(&mut out, &mut pending_high);
                    out.push(s);
                    continue;
                }
                let hex: String = chars.by_ref().take(4).collect();
                if hex.len() != 4 {
                    return None;
                }
                let unit = u16::from_str_radix(&hex, 16).ok()?;
                match unit {
                    0xD800..=0xDBFF => {
                        flush(&mut out, &mut pending_high);
                        pending_high = Some(unit);
                    }
                    0xDC00..=0xDFFF => match pending_high.take() {
                        Some(high) => out.push_str(&String::from_utf16_lossy(&[high, unit])),
                        // A lone surrogate, which a Rust string cannot hold.
                        None => out.push('\u{fffd}'),
                    },
                    _ => {
                        flush(&mut out, &mut pending_high);
                        out.push(char::from_u32(u32::from(unit)).unwrap_or('\u{fffd}'));
                    }
                }
            }
            other => {
                flush(&mut out, &mut pending_high);
                out.push(other);
            }
        }
    }
    flush(&mut out, &mut pending_high);
    Some(out)
}

/// The input with unclosed strings and brackets closed, and whether it needed closing (lang-core `autoClose`).
pub fn auto_close(input: &str) -> (String, bool) {
    let mut stack: Vec<u8> = Vec::new();
    let mut in_str: Option<u8> = None;
    let mut esc = false;
    for &c in input.as_bytes() {
        if esc {
            esc = false;
            continue;
        }
        if c == b'\\' && in_str.is_some() {
            esc = true;
            continue;
        }
        if let Some(q) = in_str {
            if c == q {
                in_str = None;
            }
            continue;
        }
        match c {
            b'"' | b'\'' => in_str = Some(c),
            b'(' | b'[' | b'{' => stack.push(c),
            b')' if stack.last() == Some(&b'(') => {
                stack.pop();
            }
            b']' if stack.last() == Some(&b'[') => {
                stack.pop();
            }
            b'}' if stack.last() == Some(&b'{') => {
                stack.pop();
            }
            _ => {}
        }
    }
    if in_str.is_none() && stack.is_empty() {
        return (input.to_owned(), false);
    }
    let mut out = input.to_owned();
    if let Some(q) = in_str {
        if esc {
            out.push('\\');
        }
        out.push(q as char);
    }
    for open in stack.iter().rev() {
        out.push(match open {
            b'(' => ')',
            b'[' => ']',
            _ => '}',
        });
    }
    (out, true)
}

/// One `name = expression` statement's tokens.
#[derive(Clone, Debug)]
pub struct RawStmt {
    pub id: String,
    /// The name is a `$variable`.
    pub state: bool,
    pub tokens: Vec<Token>,
    /// The name's offset, and the offset of the newline (or end) that ends the statement.
    pub start: Option<usize>,
    pub end: Option<usize>,
}

/// The token list cut into statements at depth-0 newlines; lines without `name =` are skipped (lang-core `split`).
pub fn split(tokens: &[Token]) -> Vec<RawStmt> {
    let mut stmts = Vec::new();
    let mut pos = 0;
    let len = tokens.len();
    let skip_line = |pos: &mut usize| {
        while *pos < len && !matches!(tokens[*pos].t, Tok::Newline | Tok::Eof) {
            *pos += 1;
        }
    };
    while pos < len {
        while pos < len && tokens[pos].t == Tok::Newline {
            pos += 1;
        }
        if pos >= len || tokens[pos].t == Tok::Eof {
            break;
        }
        let head = &tokens[pos];
        let (id, state) = match &head.t {
            Tok::Ident(s) | Tok::Type(s) => (s.clone(), false),
            Tok::StateVar(s) => (s.clone(), true),
            _ => {
                skip_line(&mut pos);
                continue;
            }
        };
        pos += 1;
        if pos >= len || tokens[pos].t != Tok::Equals {
            skip_line(&mut pos);
            continue;
        }
        pos += 1;
        let mut expr = Vec::new();
        let mut depth = 0i32;
        let mut ternary = 0i32;
        while pos < len && tokens[pos].t != Tok::Eof {
            let t = &tokens[pos].t;
            if *t == Tok::Newline && depth <= 0 && ternary <= 0 {
                let mut peek = pos + 1;
                while peek < len && tokens[peek].t == Tok::Newline {
                    peek += 1;
                }
                let next = tokens.get(peek).map(|t| &t.t);
                if next == Some(&Tok::Question) || (next == Some(&Tok::Colon) && ternary > 0) {
                    pos += 1;
                    continue;
                }
                break;
            }
            if *t == Tok::Newline {
                pos += 1;
                continue;
            }
            match t {
                Tok::LParen | Tok::LBrack | Tok::LBrace => depth += 1,
                Tok::RParen | Tok::RBrack | Tok::RBrace if depth > 0 => depth -= 1,
                Tok::Question if depth == 0 => ternary += 1,
                Tok::Colon if depth == 0 && ternary > 0 => ternary -= 1,
                _ => {}
            }
            expr.push(tokens[pos].clone());
            pos += 1;
        }
        if !expr.is_empty() {
            stmts.push(RawStmt { id, state, tokens: expr, start: head.start, end: tokens.get(pos).and_then(|t| t.start) });
        }
    }
    stmts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_unescape_as_json() {
        let t = tokenize(r#"a = "q\"d\\b\tt\u0041" 'it\'s'"#);
        assert_eq!(t[2].t, Tok::Str("q\"d\\b\ttA".into()));
        assert_eq!(t[3].t, Tok::Str("it's".into()));
    }

    #[test]
    fn minus_after_a_value_is_an_operator() {
        let t: Vec<Tok> = tokenize("a-1 -2").into_iter().map(|t| t.t).collect();
        assert_eq!(t, vec![Tok::Ident("a".into()), Tok::Minus, Tok::Num(1.0), Tok::Minus, Tok::Num(2.0), Tok::Eof]);
    }

    #[test]
    fn auto_close_closes_strings_then_brackets() {
        assert_eq!(auto_close(r#"a = X(["b"#), (r#"a = X(["b"])"#.to_owned(), true));
        assert_eq!(auto_close("a = 1"), ("a = 1".to_owned(), false));
    }
}
