//! The parser: text to a parse result, whole or streamed chunk by chunk (lang-core `parser/parser.ts`).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::ast::Ast;
use super::builtins::is_builtin_function;
use super::error::OpenUiError;
use super::evaluator::{EvalContext, evaluate};
use super::expressions::parse_expression;
use super::lexer::{RawStmt, auto_close, split, tokenize};
use super::library::{Catalog, Library};
use super::materialize::{Ctx, is_component_call, materialize_expr, materialize_value, with_statement_id};
use super::validation::{Issue, NoRootReason};
use super::value::{Element, Obj, Value};

/// A `Query(tool, args, defaults, refresh)` statement.
#[derive(Clone, Debug, PartialEq)]
pub struct QueryStatement {
    pub statement_id: String,
    pub tool: Option<Rc<Ast>>,
    pub args: Option<Rc<Ast>>,
    pub defaults: Option<Rc<Ast>>,
    pub refresh: Option<Rc<Ast>>,
    /// The `$variables` its args read.
    pub deps: Vec<String>,
    /// The queries whose results its tool or args read; it runs once each has a result.
    pub wait_for: Vec<String>,
}

/// A `Mutation(tool, args)` statement.
#[derive(Clone, Debug, PartialEq)]
pub struct MutationStatement {
    pub statement_id: String,
    pub tool: Option<Rc<Ast>>,
    pub args: Option<Rc<Ast>>,
}

/// What the parser reports besides the tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    /// The input was cut off (streaming): open strings or brackets were closed.
    pub incomplete: bool,
    /// References used but not defined (yet).
    pub unresolved: Vec<String>,
    /// Value statements the root does not reach.
    pub orphaned: Vec<String>,
    pub statement_count: usize,
    /// Validation errors; a component missing a required prop is dropped and listed here.
    pub errors: Vec<OpenUiError>,
}

/// One parse (lang-core `ParseResult`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseResult {
    pub root: Option<Rc<Element>>,
    /// Set when the entry picks a component at run time (`root = $t ? A : B`).
    pub root_expression: Option<Rc<Ast>>,
    pub meta: Meta,
    /// `$variable` defaults, `$name` → value.
    pub state: Obj,
    pub queries: Vec<QueryStatement>,
    pub mutations: Vec<MutationStatement>,
}

impl ParseResult {
    fn empty(incomplete: bool) -> ParseResult {
        ParseResult { meta: Meta { incomplete, ..Meta::default() }, ..ParseResult::default() }
    }

    /// The program has an entry to draw.
    pub fn has_root(&self) -> bool {
        self.root.is_some() || self.root_expression.is_some()
    }
}

/// A typed statement (lang-core `Statement`).
#[derive(Clone, Debug)]
enum Statement {
    Value { id: String, expr: Rc<Ast> },
    State { id: String, init: Rc<Ast> },
    Query { id: String, args: Vec<Rc<Ast>>, expr: Rc<Ast> },
    Mutation { id: String, args: Vec<Rc<Ast>>, expr: Rc<Ast> },
}

impl Statement {
    fn id(&self) -> &str {
        match self {
            Statement::Value { id, .. }
            | Statement::State { id, .. }
            | Statement::Query { id, .. }
            | Statement::Mutation { id, .. } => id,
        }
    }

    fn expr(&self) -> &Rc<Ast> {
        match self {
            Statement::Value { expr, .. } | Statement::Query { expr, .. } | Statement::Mutation { expr, .. } => expr,
            Statement::State { init, .. } => init,
        }
    }
}

/// Statements by name in first-seen order; a later statement of the same name replaces it in place.
#[derive(Clone, Default)]
struct StmtMap {
    order: Vec<Rc<Statement>>,
    index: HashMap<String, usize>,
}

impl StmtMap {
    fn set(&mut self, stmt: Rc<Statement>) {
        match self.index.get(stmt.id()) {
            Some(i) => self.order[*i] = stmt,
            None => {
                self.index.insert(stmt.id().to_owned(), self.order.len());
                self.order.push(stmt);
            }
        }
    }

    fn get(&self, id: &str) -> Option<&Rc<Statement>> {
        self.index.get(id).map(|i| &self.order[*i])
    }

    fn len(&self) -> usize {
        self.order.len()
    }

    fn clear(&mut self) {
        self.order.clear();
        self.index.clear();
    }
}

/// Every component call gets an id: the statement's own call its name, an inline one `name.n` in walk order.
fn stamp(node: &mut Rc<Ast>, id: &str, n: &mut usize, root: bool) {
    let node = Rc::make_mut(node);
    if is_component_call(node)
        && let Ast::Comp { component_id, .. } = node
    {
        *component_id = Some(if root {
            id.to_owned()
        } else {
            *n += 1;
            format!("{id}.{}", *n - 1)
        });
    }
    match node {
        Ast::Comp { args, .. } => args.iter_mut().for_each(|a| stamp(a, id, n, false)),
        Ast::Arr(els) => els.iter_mut().for_each(|e| stamp(e, id, n, false)),
        Ast::Obj(entries) => entries.iter_mut().for_each(|(_, v)| stamp(v, id, n, false)),
        Ast::BinOp { left, right, .. } => {
            stamp(left, id, n, false);
            stamp(right, id, n, false);
        }
        Ast::Unary { operand, .. } => stamp(operand, id, n, false),
        Ast::Ternary { cond, then, els } => {
            stamp(cond, id, n, false);
            stamp(then, id, n, false);
            stamp(els, id, n, false);
        }
        Ast::Member { obj, .. } => stamp(obj, id, n, false),
        Ast::Index { obj, index } => {
            stamp(obj, id, n, false);
            stamp(index, id, n, false);
        }
        Ast::Assign { value, .. } => stamp(value, id, n, false),
        _ => {}
    }
}

fn classify(raw: &RawStmt) -> Rc<Statement> {
    let mut expr = Rc::new(parse_expression(&raw.tokens));
    stamp(&mut expr, &raw.id, &mut 0, true);
    let id = raw.id.clone();
    Rc::new(match &*expr {
        Ast::Comp { name, args, .. } if name == "Query" => Statement::Query { id, args: args.clone(), expr: expr.clone() },
        Ast::Comp { name, args, .. } if name == "Mutation" => {
            Statement::Mutation { id, args: args.clone(), expr: expr.clone() }
        }
        _ if raw.state => Statement::State { id, init: expr },
        _ => Statement::Value { id, expr },
    })
}

/// The `$variables` an expression reads.
fn state_refs(node: &Ast) -> Vec<String> {
    let mut refs: Vec<String> = Vec::new();
    node.walk(&mut |n| {
        if let Ast::StateRef(s) = n
            && !refs.contains(s)
        {
            refs.push(s.clone());
        }
    });
    refs
}

/// The queries whose results these expressions read.
fn query_reads(nodes: &[Option<&Rc<Ast>>]) -> Vec<String> {
    let mut reads: Vec<String> = Vec::new();
    for node in nodes.iter().flatten() {
        node.walk(&mut |n| {
            if let Ast::RuntimeRef { name, ref_type: super::ast::RefType::Query } = n
                && !reads.contains(name)
            {
                reads.push(name.clone());
            }
        });
    }
    reads
}

/// Queries that read each other's results, around a loop: each loop, members in statement order.
fn query_cycles(queries: &[QueryStatement]) -> Vec<Vec<String>> {
    let order: HashMap<&str, usize> = queries.iter().enumerate().map(|(i, q)| (q.statement_id.as_str(), i)).collect();
    let reads: HashMap<&str, &[String]> = queries.iter().map(|q| (q.statement_id.as_str(), q.wait_for.as_slice())).collect();
    let mut done: HashSet<String> = HashSet::new();
    let mut path: Vec<String> = Vec::new();
    let mut cycles = Vec::new();
    fn visit(
        id: &str,
        reads: &HashMap<&str, &[String]>,
        order: &HashMap<&str, usize>,
        done: &mut HashSet<String>,
        path: &mut Vec<String>,
        cycles: &mut Vec<Vec<String>>,
    ) {
        path.push(id.to_owned());
        for dep in reads[id].iter() {
            if let Some(at) = path.iter().position(|p| p == dep) {
                let mut cycle = path[at..].to_vec();
                cycle.sort_by_key(|c| order[c.as_str()]);
                cycles.push(cycle);
            } else if reads.contains_key(dep.as_str()) && !done.contains(dep) {
                visit(dep, reads, order, done, path, cycles);
            }
        }
        path.pop();
        done.insert(id.to_owned());
    }
    for q in queries {
        if !done.contains(&q.statement_id) {
            visit(&q.statement_id, &reads, &order, &mut done, &mut path, &mut cycles);
        }
    }
    cycles
}

/// Every call in the expression is a built-in function such as `@Count`.
fn only_builtin_functions(node: &Ast) -> bool {
    let mut ok = true;
    node.walk(&mut |n| {
        if let Ast::Comp { name, .. } = n
            && !is_builtin_function(name)
        {
            ok = false;
        }
    });
    ok
}

/// A state default: evaluated once with the defaults above it; one that calls a library function or action is null.
fn state_default(value: Value, declared: &Obj) -> Value {
    match value {
        Value::Ast(ast) => {
            if !only_builtin_functions(&ast) {
                return Value::Null;
            }
            let get = |name: &str| declared.get(name).filter(|v| !v.is_nullish()).cloned().unwrap_or(Value::Null);
            let resolve = |_: &str| Value::Null;
            let cx = EvalContext { get_state: &get, resolve_ref: &resolve, ..EvalContext::empty() };
            evaluate(&ast, &cx, None)
        }
        Value::Arr(items) => Value::from(items.iter().map(|v| state_default(v.clone(), declared)).collect::<Vec<_>>()),
        Value::Obj(obj) => {
            Value::from(obj.iter().map(|(k, v)| (k.clone(), state_default(v.clone(), declared))).collect::<Obj>())
        }
        other => other,
    }
}

/// Follows references to the entry's value: a component call that did not render was dropped by validation.
fn resolves_to_component_call(node: Option<&Rc<Ast>>, syms: &HashMap<String, Rc<Ast>>) -> bool {
    let mut seen = HashSet::new();
    let mut node = node.cloned();
    while let Some(n) = node.clone() {
        let Ast::Ref(name) = &*n else { break };
        if !seen.insert(name.clone()) {
            break;
        }
        node = syms.get(name).cloned();
    }
    node.is_some_and(|n| is_component_call(&n))
}

fn contains_component(node: &Ast) -> bool {
    let mut found = false;
    node.walk(&mut |n| found |= is_component_call(n));
    found
}

/// A `$name` at the end of streamed text, which may still be growing (`$d` of `$dishes`).
struct PartialRef<'a> {
    name: String,
    stmts: &'a [Rc<Statement>],
}

fn build_result(
    stmts: &StmtMap,
    incomplete: bool,
    count: usize,
    lib: &Library,
    partial_ref: Option<PartialRef>,
) -> ParseResult {
    let cat: &Catalog = lib.catalog();
    let root_name = lib.root();
    let entry: Option<(String, bool)> = if stmts.get("root").is_some() {
        Some(("root".into(), false))
    } else {
        stmts.order.iter().find_map(|s| match &**s {
            Statement::Value { id, expr } if is_component_call(expr) => match &**expr {
                Ast::Comp { name, .. } if Some(name.as_str()) == root_name => Some((id.clone(), true)),
                _ => None,
            },
            _ => None,
        })
    };
    let syms: HashMap<String, Rc<Ast>> = stmts.order.iter().map(|s| (s.id().to_owned(), s.expr().clone())).collect();
    let unreached: Vec<String> = stmts
        .order
        .iter()
        .filter(|s| matches!(***s, Statement::Value { .. }) && entry.as_ref().is_none_or(|(e, _)| e != s.id()))
        .map(|s| s.id().to_owned())
        .collect();
    let mut cx = Ctx::new(&syms, cat, incomplete);
    cx.unreached = Some(unreached);
    cx.checks.statement = entry.as_ref().map(|(id, _)| id.clone());

    let mut root = None;
    let mut root_expression = None;
    if let Some((id, _)) = &entry {
        match materialize_value(&syms[id], &mut cx) {
            Value::Element(el) => root = Some(with_statement_id(el, id)),
            Value::Ast(ast) if contains_component(&ast) => root_expression = Some(ast),
            _ => {}
        }
    }

    // Statements: state defaults, queries and mutations.
    let mut state = Obj::new();
    let mut queries = Vec::new();
    let mut mutations = Vec::new();
    for stmt in &stmts.order {
        match &**stmt {
            Statement::State { id, init } => {
                let v = materialize_value(init, &mut cx);
                let v = state_default(v, &state);
                state.insert(id.clone(), v);
            }
            Statement::Query { id, args, .. } => {
                let args: Vec<Rc<Ast>> =
                    cx.with_statement(id, |cx| args.iter().map(|a| Rc::new(materialize_expr(a, cx))).collect());
                queries.push(QueryStatement {
                    statement_id: id.clone(),
                    deps: args.get(1).map(|a| state_refs(a)).unwrap_or_default(),
                    wait_for: query_reads(&[args.first(), args.get(1)]),
                    tool: args.first().cloned(),
                    args: args.get(1).cloned(),
                    defaults: args.get(2).cloned(),
                    refresh: args.get(3).cloned(),
                });
            }
            Statement::Mutation { id, args, .. } => {
                let args: Vec<Rc<Ast>> =
                    cx.with_statement(id, |cx| args.iter().map(|a| Rc::new(materialize_expr(a, cx))).collect());
                mutations.push(MutationStatement {
                    statement_id: id.clone(),
                    tool: args.first().cloned(),
                    args: args.get(1).cloned(),
                });
            }
            Statement::Value { .. } => {}
        }
    }
    for cycle in query_cycles(&queries) {
        cx.with_statement(&cycle[0], |cx| cx.checks.push("Query", "", Issue::QueryCycle { cycle: &cycle }));
    }
    // A `$variable` used but not declared is declared null.
    for stmt in &stmts.order {
        let nodes: Vec<&Rc<Ast>> = match &**stmt {
            Statement::State { init, .. } => vec![init],
            Statement::Value { expr, .. } => vec![expr],
            Statement::Query { args, .. } | Statement::Mutation { args, .. } => args.iter().collect(),
        };
        for node in nodes {
            for dep in state_refs(node) {
                if let Some(p) = &partial_ref
                    && p.name == dep
                    && p.stmts.iter().any(|s| Rc::ptr_eq(s, stmt))
                {
                    continue;
                }
                if !state.contains_key(&dep) {
                    state.insert(dep, Value::Null);
                }
            }
        }
    }

    cx.checks.statement = entry.as_ref().map(|(id, _)| id.clone());
    let component = root_name.unwrap_or_default();
    match &entry {
        None => cx.checks.push(component, "", Issue::NoRoot { reason: NoRootReason::Missing }),
        Some((id, fallback)) => {
            if root.is_none() && root_expression.is_none() && !resolves_to_component_call(syms.get(id), &syms) {
                cx.checks.push(component, "", Issue::NoRoot { reason: NoRootReason::NotComponent });
            } else if *fallback {
                let reason = if root.is_some() { NoRootReason::Fallback } else { NoRootReason::Missing };
                cx.checks.push(component, "", Issue::NoRoot { reason });
            }
        }
    }
    let orphaned = if entry.is_some() { cx.unreached.take().unwrap_or_default() } else { Vec::new() };
    ParseResult {
        root,
        root_expression,
        meta: Meta { incomplete, unresolved: cx.unres, orphaned, statement_count: count, errors: cx.checks.errors },
        state,
        queries,
        mutations,
    }
}

/// JavaScript `String.prototype.trim`.
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// `^\s*\$?[A-Za-z_]\w*\s*=(?!=)`: text that starts a statement.
fn statement_start(text: &str) -> bool {
    let rest = text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let rest = rest.strip_prefix('$').unwrap_or(rest);
    let bytes = rest.as_bytes();
    if bytes.is_empty() || !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_') {
        return false;
    }
    let end = bytes.iter().position(|b| !(b.is_ascii_alphanumeric() || *b == b'_')).unwrap_or(bytes.len());
    let rest = rest[end..].trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    rest.starts_with('=') && !rest.starts_with("==")
}

/// `^[ \t]*```[ \t]*([\w.+-]*)[ \t]*(.*?)[ \t]*\r?$`: a fence line's tag and the rest of the line.
fn fence_line(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start_matches([' ', '\t']).strip_prefix("```")?;
    let rest = rest.trim_start_matches([' ', '\t']);
    let tag_end = rest
        .bytes()
        .position(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'+' | b'-')))
        .unwrap_or(rest.len());
    let (tag, rest) = rest.split_at(tag_end);
    let rest = rest.trim_start_matches([' ', '\t']);
    let rest = rest.strip_suffix('\r').unwrap_or(rest);
    let rest = rest.trim_end_matches([' ', '\t']);
    let rest = rest.strip_suffix('\r').unwrap_or(rest).trim_end_matches([' ', '\t']);
    Some((tag, rest))
}

fn opener_code(tag: &str, rest: &str) -> Option<String> {
    if statement_start(rest) {
        return Some(rest.to_owned());
    }
    if !tag.is_empty() && rest.starts_with('=') && !rest.starts_with("==") {
        return Some(format!("{tag} {rest}"));
    }
    None
}

struct Scan {
    open: bool,
    depth: usize,
}

fn scan_code(line: &str, state: &mut Scan) {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if state.open {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                state.open = false;
            }
        } else if c == b'"' {
            state.open = true;
        } else if matches!(c, b'(' | b'[' | b'{') {
            state.depth += 1;
        } else if matches!(c, b')' | b']' | b'}') && state.depth > 0 {
            state.depth -= 1;
        }
        i += 1;
    }
}

/// A block's first code line (after blank and comment lines) starts a statement.
fn starts_program(block: &str) -> bool {
    let mut rest = block;
    // `^(\s*(\/\/|#)[^\n]*\n)+`
    loop {
        let trimmed = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if (trimmed.starts_with("//") || trimmed.starts_with('#'))
            && let Some(nl) = trimmed.find('\n')
        {
            rest = &trimmed[nl + 1..];
            continue;
        }
        break;
    }
    statement_start(rest)
}

/// The program from markdown code fences, or the input when no fence holds one (lang-core `stripFences`).
pub fn strip_fences(input: &str) -> String {
    if !input.contains("```") {
        return input.to_owned();
    }
    let mut blocks: Vec<String> = Vec::new();
    let mut outside: Vec<&str> = Vec::new();
    let mut body: Option<Vec<String>> = None;
    let mut script = false;
    let mut scan = Scan { open: false, depth: 0 };
    for line in input.split('\n') {
        let fence = if scan.open { None } else { fence_line(line) };
        let Some((tag, rest)) = fence else {
            if script {
                continue;
            }
            match &mut body {
                Some(b) => b.push(line.to_owned()),
                None => outside.push(line),
            }
            if scan.open || scan.depth > 0 || body.is_some() || statement_start(line) {
                scan_code(line, &mut scan);
            }
            continue;
        };
        scan.depth = 0;
        if let Some(b) = body.take() {
            if !script {
                blocks.push(b.join("\n"));
            }
            script = false;
            continue;
        }
        if rest.contains("```") {
            continue;
        }
        let code = opener_code(tag, rest);
        script = tag.eq_ignore_ascii_case("openui-js");
        body = Some(code.into_iter().collect());
    }
    if let Some(b) = body
        && !script
    {
        blocks.push(b.join("\n"));
    }
    if blocks.iter().any(|b| starts_program(b)) {
        return blocks.join("\n");
    }
    let unfenced = outside.iter().any(|l| statement_start(l));
    if unfenced || blocks.iter().all(|b| js_trim(b).is_empty()) { outside.join("\n") } else { blocks.join("\n") }
}

/// `//` and `#` line comments outside strings removed (lang-core `stripComments`).
fn strip_comments(input: &str) -> String {
    let mut in_str: Option<u8> = None;
    let mut out: Vec<String> = Vec::new();
    for line in input.split('\n') {
        let bytes = line.as_bytes();
        let mut i = 0;
        let mut cut = None;
        while i < bytes.len() {
            let c = bytes[i];
            if let Some(q) = in_str {
                if c == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if c == q {
                    in_str = None;
                }
                i += 1;
                continue;
            }
            if c == b'"' || c == b'\'' {
                in_str = Some(c);
                i += 1;
                continue;
            }
            if (c == b'/' && bytes.get(i + 1) == Some(&b'/')) || c == b'#' {
                cut = Some(i);
                break;
            }
            i += 1;
        }
        out.push(match cut {
            Some(at) => line[..at].trim_end_matches(|c: char| c.is_whitespace() || c == '\u{feff}').to_owned(),
            None => line.to_owned(),
        });
    }
    out.join("\n")
}

/// Fences and comments stripped, whitespace trimmed.
fn preprocess(input: &str) -> String {
    js_trim(&strip_comments(&strip_fences(js_trim(input)))).to_owned()
}

/// Parses a whole program.
pub fn parse(input: &str, lib: &Library) -> ParseResult {
    let trimmed = preprocess(input);
    if trimmed.is_empty() {
        return ParseResult::empty(true);
    }
    let (text, incomplete) = auto_close(&trimmed);
    let raws = split(&tokenize(&text));
    if raws.is_empty() {
        return ParseResult::empty(incomplete);
    }
    let mut map = StmtMap::default();
    for raw in &raws {
        map.set(classify(raw));
    }
    let count = map.len();
    build_result(&map, incomplete, count, lib, None)
}

/// A parser fed one chunk at a time: completed statements are parsed once and kept, the pending tail is parsed
/// again with each chunk (lang-core `createStreamParser`).
#[derive(Clone)]
pub struct StreamParser {
    lib: Library,
    buf: String,
    cleaned: String,
    completed_end: usize,
    completed: StmtMap,
    completed_count: usize,
}

impl StreamParser {
    pub fn new(lib: Library) -> StreamParser {
        StreamParser {
            lib,
            buf: String::new(),
            cleaned: String::new(),
            completed_end: 0,
            completed: StmtMap::default(),
            completed_count: 0,
        }
    }

    /// The text so far.
    pub fn text(&self) -> &str {
        &self.buf
    }

    /// Appends a chunk; `complete` once the stream has ended.
    pub fn push(&mut self, chunk: &str, complete: bool) -> ParseResult {
        self.buf.push_str(chunk);
        self.result(complete)
    }

    /// The whole text so far: appended when it extends the last text, otherwise the parser starts over.
    pub fn set(&mut self, full: &str, complete: bool) -> ParseResult {
        if full.len() < self.buf.len() || !full.starts_with(&self.buf) {
            self.reset();
        }
        let delta = full[self.buf.len()..].to_owned();
        self.buf.push_str(&delta);
        self.result(complete)
    }

    fn reset(&mut self) {
        self.buf.clear();
        self.cleaned.clear();
        self.completed_end = 0;
        self.completed.clear();
        self.completed_count = 0;
    }

    fn add(&mut self, text: &str) {
        let t = js_trim(text);
        if t.is_empty() {
            return;
        }
        for raw in split(&tokenize(t)) {
            self.completed.set(classify(&raw));
            self.completed_count += 1;
        }
    }

    fn refresh_cleaned(&mut self) {
        let next = preprocess(&self.buf);
        let prefix_end = self.completed_end.min(self.cleaned.len());
        if !next.starts_with(&self.cleaned[..prefix_end]) {
            self.completed_end = 0;
            self.completed.clear();
            self.completed_count = 0;
        }
        self.cleaned = next;
    }

    /// Completes the statements that end in the new text; returns where the pending one starts.
    fn scan(&mut self) -> usize {
        let mut depth = 0usize;
        let mut ternary = 0usize;
        let mut in_str: Option<u8> = None;
        let mut esc = false;
        let mut stmt_start = self.completed_end;
        let cleaned = std::mem::take(&mut self.cleaned);
        let bytes = cleaned.as_bytes();
        let mut i = self.completed_end;
        while i < bytes.len() {
            let c = bytes[i];
            if esc {
                esc = false;
                i += 1;
                continue;
            }
            if c == b'\\' && in_str.is_some() {
                esc = true;
                i += 1;
                continue;
            }
            if let Some(q) = in_str {
                if c == q {
                    in_str = None;
                }
                i += 1;
                continue;
            }
            match c {
                b'"' | b'\'' => in_str = Some(c),
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                b'?' if depth == 0 => ternary += 1,
                b':' if depth == 0 && ternary > 0 => ternary -= 1,
                b'\n' if depth == 0 && ternary == 0 => {
                    let mut peek = i + 1;
                    while peek < bytes.len() && matches!(bytes[peek], b' ' | b'\t' | b'\r' | b'\n') {
                        peek += 1;
                    }
                    if peek < bytes.len() && (bytes[peek] == b'?' || (bytes[peek] == b':' && ternary > 0)) {
                        i += 1;
                        continue;
                    }
                    let t = js_trim(&cleaned[stmt_start..i]).to_owned();
                    if !t.is_empty() {
                        self.add(&t);
                    }
                    stmt_start = i + 1;
                    self.completed_end = i + 1;
                }
                _ => {}
            }
            i += 1;
        }
        self.cleaned = cleaned;
        stmt_start
    }

    /// The result so far; `complete` once the stream has ended.
    pub fn result(&mut self, complete: bool) -> ParseResult {
        self.refresh_cleaned();
        let pending_start = self.scan();
        let pending = js_trim(&self.cleaned[pending_start..]).to_owned();
        if pending.is_empty() {
            if self.completed_count == 0 {
                return ParseResult::empty(true);
            }
            return build_result(&self.completed, false, self.completed_count, &self.lib, None);
        }
        let (closed, incomplete) = auto_close(&pending);
        let raws = split(&tokenize(&closed));
        if raws.is_empty() {
            if self.completed_count == 0 {
                return ParseResult::empty(incomplete);
            }
            return build_result(&self.completed, incomplete, self.completed_count, &self.lib, None);
        }
        let mut all = self.completed.clone();
        let mut pending_stmts = Vec::new();
        for raw in &raws {
            if self.completed.get(&raw.id).is_some() && incomplete {
                continue;
            }
            let stmt = classify(raw);
            all.set(stmt.clone());
            pending_stmts.push(stmt);
        }
        // A `$name` ending the raw text may still be growing: skipped unless the stream is complete or the name
        // already appears whole in the pending text.
        let tail = if complete { None } else { trailing_state_var(&self.buf) };
        let tail = tail.filter(|tail| {
            pending.ends_with(tail.as_str()) && !appears_whole(&pending[..pending.len() - tail.len()], tail)
        });
        let count = self.completed_count + raws.len();
        let partial_ref = tail.map(|name| PartialRef { name, stmts: &pending_stmts });
        build_result(&all, incomplete, count, &self.lib, partial_ref)
    }
}

/// `/\$\w+$/`: a `$name` at the very end.
fn trailing_state_var(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = bytes.len();
    while i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_') {
        i -= 1;
    }
    (i > 0 && i < bytes.len() && bytes[i - 1] == b'$').then(|| text[i - 1..].to_owned())
}

/// `tail` occurs in `text` not followed by a word character.
fn appears_whole(text: &str, tail: &str) -> bool {
    text.match_indices(tail).any(|(at, _)| {
        text.as_bytes().get(at + tail.len()).is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'_'))
    })
}
