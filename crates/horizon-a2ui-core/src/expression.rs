//! The `${...}` template language of `formatString`: literal text, data paths (`${/user/name}`, `${name}`) and
//! renderer function calls (`${formatDate(value: ${/date}, format: 'yyyy')}`). Same grammar, limits and errors as the
//! A2UI reference parsers (Python `expression_parser.py`, TypeScript `expression_parser.ts`).

use serde_json::{Number, Value};
use unicode_ident::is_xid_continue;

use crate::error::{A2uiError, Result};

pub const MAX_TEMPLATE_LENGTH: usize = 10_000;
pub const MAX_PARTS: usize = 1_000;
/// Nesting limit for interpolations and call arguments; every reference engine uses 100.
pub const MAX_DEPTH: usize = 100;

/// One parsed part of a template, or one call argument.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// Text, a quoted string, a number or a boolean (`null` parses to `""`).
    Literal(Value),
    /// A JSON Pointer, absolute (`/a/b`) or relative to the data context (`name`).
    Path(String),
    /// A function call with named arguments, in written order.
    Call { name: String, args: Vec<(String, Expr)> },
}

impl Expr {
    /// The reference parsers' JSON shape (`"text"`, `{path}`, `{call, args, returnType}`), for conformance tests.
    pub fn to_json(&self) -> Value {
        match self {
            Expr::Literal(value) => value.clone(),
            Expr::Path(path) => serde_json::json!({ "path": path }),
            Expr::Call { name, args } => {
                let args: serde_json::Map<String, Value> =
                    args.iter().map(|(key, value)| (key.clone(), value.to_json())).collect();
                serde_json::json!({ "call": name, "args": args, "returnType": "any" })
            }
        }
    }
}

/// Parses a template into parts; adjacent literal text is joined, empty text dropped.
pub fn parse_template(input: &str) -> Result<Vec<Expr>> {
    parse(&input.chars().collect::<Vec<_>>(), 0)
}

fn error(message: impl Into<String>) -> A2uiError {
    A2uiError::expression(message)
}

fn parse(input: &[char], depth: usize) -> Result<Vec<Expr>> {
    if depth > MAX_DEPTH {
        return Err(error("Max recursion depth reached in parse"));
    }
    if input.len() > MAX_TEMPLATE_LENGTH {
        return Err(error(format!(
            "Expression template length ({}) exceeds maximum limit ({MAX_TEMPLATE_LENGTH})",
            input.len()
        )));
    }
    let mut parts: Vec<Expr> = Vec::new();
    let mut text = String::new();
    let mut s = Scanner { input, pos: 0 };
    let mut count = 0;
    while !s.at_end() {
        count += 1;
        if count > MAX_PARTS {
            return Err(error(format!("Expression parts count exceeds maximum limit ({MAX_PARTS})")));
        }
        if s.starts_with("${") {
            s.pos += 2;
            let content = s.interpolation_content()?;
            let part = parse_expression(content, depth + 1)?;
            push_part(&mut parts, &mut text, part);
        } else if s.starts_with("\\${") {
            s.pos += 3;
            text.push_str("${");
        } else {
            while !s.at_end() && !s.starts_with("${") && !s.starts_with("\\${") {
                text.push(s.next());
            }
        }
    }
    if !text.is_empty() {
        parts.push(Expr::Literal(Value::String(text)));
    }
    Ok(parts)
}

fn push_part(parts: &mut Vec<Expr>, text: &mut String, part: Expr) {
    match part {
        Expr::Literal(Value::String(literal)) => text.push_str(&literal),
        part => {
            if !text.is_empty() {
                parts.push(Expr::Literal(Value::String(std::mem::take(text))));
            }
            parts.push(part);
        }
    }
}

fn parse_expression(expr: &[char], depth: usize) -> Result<Expr> {
    if depth > MAX_DEPTH {
        return Err(error("Max recursion depth reached in parse"));
    }
    let trimmed = trim(expr);
    if trimmed.is_empty() {
        return Ok(Expr::Literal(Value::String(String::new())));
    }
    let mut s = Scanner { input: trimmed, pos: 0 };
    let result = expression(&mut s, depth)?;
    if !s.at_end() {
        let rest: String = s.input[s.pos..].iter().collect();
        return Err(error(format!("Unexpected characters at end of expression: '{rest}'")));
    }
    Ok(result)
}

fn trim(chars: &[char]) -> &[char] {
    let start = chars.iter().position(|c| !c.is_whitespace()).unwrap_or(chars.len());
    let end = chars.iter().rposition(|c| !c.is_whitespace()).map_or(start, |end| end + 1);
    &chars[start..end]
}

fn expression(s: &mut Scanner, depth: usize) -> Result<Expr> {
    if depth > MAX_DEPTH {
        return Err(error("Max recursion depth reached in parse"));
    }
    s.skip_whitespace();
    if s.at_end() {
        return Ok(Expr::Literal(Value::String(String::new())));
    }
    if s.starts_with("${") {
        s.pos += 2;
        let content = s.interpolation_content()?;
        return parse_expression(content, depth + 1);
    }
    if s.peek(0) == '\'' || s.peek(0) == '"' {
        return Ok(Expr::Literal(Value::String(s.string_literal())));
    }
    if s.at_number() {
        return Ok(Expr::Literal(Value::Number(s.number_literal()?)));
    }
    if s.keyword("true") {
        return Ok(Expr::Literal(Value::Bool(true)));
    }
    if s.keyword("false") {
        return Ok(Expr::Literal(Value::Bool(false)));
    }
    if s.keyword("null") {
        return Ok(Expr::Literal(Value::String(String::new())));
    }
    let token = s.path_or_identifier()?;
    s.skip_whitespace();
    if s.peek(0) == '(' {
        return function_call(token, s, depth);
    }
    if token.starts_with('@') {
        return Err(error(format!("Expected '(' after function name '{token}'")));
    }
    if token.is_empty() {
        return Ok(Expr::Literal(Value::String(String::new())));
    }
    Ok(Expr::Path(token))
}

fn function_call(name: String, s: &mut Scanner, depth: usize) -> Result<Expr> {
    s.pos += 1;
    s.skip_whitespace();
    let mut args = Vec::new();
    while !s.at_end() && s.peek(0) != ')' {
        let start = s.pos;
        while !s.at_end() && is_xid_continue(s.peek(0)) {
            s.pos += 1;
        }
        let arg: String = s.input[start..s.pos].iter().collect();
        s.skip_whitespace();
        if !s.eat(':') {
            return Err(error(format!("Expected ':' after argument name '{arg}' in function '{name}'")));
        }
        s.skip_whitespace();
        let value = expression(s, depth + 1)?;
        match args.iter_mut().find(|(key, _): &&mut (String, Expr)| *key == arg) {
            Some(slot) => slot.1 = value,
            None => args.push((arg, value)),
        }
        s.skip_whitespace();
        if s.eat(',') {
            s.skip_whitespace();
        }
    }
    if !s.eat(')') {
        return Err(error(format!("Expected ')' after function arguments for '{name}'")));
    }
    Ok(Expr::Call { name, args })
}

struct Scanner<'a> {
    input: &'a [char],
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn at_end(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn peek(&self, offset: usize) -> char {
        self.input.get(self.pos + offset).copied().unwrap_or('\0')
    }

    fn next(&mut self) -> char {
        let c = self.peek(0);
        self.pos += 1;
        c
    }

    fn eat(&mut self, expected: char) -> bool {
        let matched = !self.at_end() && self.peek(0) == expected;
        if matched {
            self.pos += 1;
        }
        matched
    }

    fn starts_with(&self, text: &str) -> bool {
        text.chars().enumerate().all(|(offset, c)| self.input.get(self.pos + offset) == Some(&c))
    }

    fn keyword(&mut self, keyword: &str) -> bool {
        let len = keyword.chars().count();
        if self.starts_with(keyword) && !is_xid_continue(self.peek(len)) {
            self.pos += len;
            return true;
        }
        false
    }

    fn skip_whitespace(&mut self) {
        while !self.at_end() && self.peek(0).is_whitespace() {
            self.pos += 1;
        }
    }

    /// Everything up to the `}` closing the `${` just consumed; quoted strings may hold braces.
    fn interpolation_content(&mut self) -> Result<&'a [char]> {
        let start = self.pos;
        let mut balance = 1;
        while !self.at_end() && balance > 0 {
            match self.next() {
                '{' => balance += 1,
                '}' => balance -= 1,
                quote @ ('\'' | '"') => {
                    while !self.at_end() {
                        match self.next() {
                            '\\' => self.pos += 1,
                            c if c == quote => break,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        if balance > 0 {
            return Err(error("Unclosed interpolation: missing '}'"));
        }
        Ok(&self.input[start..self.pos - 1])
    }

    fn string_literal(&mut self) -> String {
        let quote = self.next();
        let mut out = String::new();
        while !self.at_end() {
            match self.next() {
                '\\' => match self.next() {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    '\0' => {}
                    c => out.push(c),
                },
                c if c == quote => break,
                c => out.push(c),
            }
        }
        out
    }

    /// A digit, or `.` then a digit, optionally after one `+`/`-`.
    fn at_number(&self) -> bool {
        let offset = usize::from(matches!(self.peek(0), '-' | '+'));
        self.peek(offset).is_ascii_digit() || (self.peek(offset) == '.' && self.peek(offset + 1).is_ascii_digit())
    }

    fn number_literal(&mut self) -> Result<Number> {
        let start = self.pos;
        if matches!(self.peek(0), '-' | '+') {
            self.pos += 1;
        }
        while !self.at_end() && (self.peek(0).is_ascii_digit() || self.peek(0) == '.') {
            self.pos += 1;
        }
        if matches!(self.peek(0), 'e' | 'E') {
            self.pos += 1;
            if matches!(self.peek(0), '+' | '-') {
                self.pos += 1;
            }
            while self.peek(0).is_ascii_digit() {
                self.pos += 1;
            }
        }
        let text: String = self.input[start..self.pos].iter().collect();
        if !valid_number(&text) {
            return Err(error(format!("Invalid number literal: '{text}'")));
        }
        let float: f64 = text.parse().map_err(|_| error(format!("Invalid number literal: '{text}'")))?;
        if !float.is_finite() {
            return Err(error(format!("Number literal is out of range: '{text}'")));
        }
        if !text.contains(['.', 'e', 'E']) {
            let digits = text.trim_start_matches(['+', '-']).trim_start_matches('0');
            let negative = text.starts_with('-');
            if let Ok(magnitude) = digits.parse::<i64>().or_else(|e| if digits.is_empty() { Ok(0) } else { Err(e) }) {
                return Ok(Number::from(if negative { -magnitude } else { magnitude }));
            }
        }
        Ok(number_from_f64(float))
    }

    /// `@name` (ASCII) for system functions, else a run of XID_Continue characters, `/`, `.` and `-`.
    fn path_or_identifier(&mut self) -> Result<String> {
        let start = self.pos;
        if self.peek(0) == '@' {
            if !(self.peek(1).is_ascii_alphabetic() || self.peek(1) == '_') {
                return Err(error("Invalid identifier starting with '@' in expression"));
            }
            self.pos += 1;
            while !self.at_end() && (self.peek(0).is_ascii_alphanumeric() || self.peek(0) == '_') {
                self.pos += 1;
            }
        } else {
            while !self.at_end() && (is_xid_continue(self.peek(0)) || matches!(self.peek(0), '/' | '.' | '-')) {
                self.pos += 1;
            }
        }
        Ok(self.input[start..self.pos].iter().collect())
    }
}

/// `^[+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]+)?$`
fn valid_number(text: &str) -> bool {
    let bytes = text.trim_start_matches(['+', '-']).as_bytes();
    if text.len() - bytes.len() > 1 {
        return false;
    }
    let mut i = 0;
    let int_digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    i += int_digits;
    let mut frac_digits = 0;
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        frac_digits = bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();
        i += frac_digits;
    }
    if int_digits == 0 && frac_digits == 0 {
        return false;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exp_digits = bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();
        if exp_digits == 0 {
            return false;
        }
        i += exp_digits;
    }
    i == bytes.len()
}

/// A JSON number for `value`: an integer when it is whole and exact (`-0` becomes `0`), else a float.
pub fn number_from_f64(value: f64) -> Number {
    if value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        return Number::from(value as i64);
    }
    Number::from_f64(value).unwrap_or_else(|| Number::from(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parts(input: &str) -> Value {
        Value::Array(parse_template(input).unwrap().iter().map(Expr::to_json).collect())
    }

    #[test]
    fn parses_paths_calls_and_literals() {
        assert_eq!(parts("a ${x} b"), json!(["a ", {"path": "x"}, " b"]));
        assert_eq!(parts("\\${x} ${'y'}"), json!(["${x} y"]));
        assert_eq!(
            parts("${f(a: 1, b: g())}"),
            json!([{"call": "f", "returnType": "any",
            "args": {"a": 1, "b": {"call": "g", "args": {}, "returnType": "any"}}}])
        );
        assert_eq!(parts("${-.5E-1} ${007} ${-0}"), json!([-0.05, " ", 7, " ", 0]));
        assert!(parse_template("${1.2.3}").unwrap_err().message.contains("Invalid number literal"));
        assert!(parse_template("${1e999}").unwrap_err().message.contains("out of range"));
    }
}
