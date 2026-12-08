//! Editing: a patch merged into a program, unreachable statements collected (lang-core `parser/merge.ts`).

use std::collections::{HashMap, HashSet};

use super::ast::Ast;
use super::expressions::parse_expression;
use super::lexer::{split, tokenize};
use super::parser::strip_fences;

struct Parsed {
    id: String,
    ast: Ast,
    raw: String,
}

fn statements(input: &str) -> Vec<Parsed> {
    split(&tokenize(input))
        .into_iter()
        .map(|stmt| {
            let start = stmt.start.unwrap_or(0).min(input.len());
            let end = stmt.end.unwrap_or(input.len()).min(input.len()).max(start);
            Parsed { id: stmt.id.clone(), ast: parse_expression(&stmt.tokens), raw: input[start..end].trim_end().to_owned() }
        })
        .collect()
}

fn refs(node: &Ast, out: &mut HashSet<String>) {
    node.walk(&mut |n| match n {
        Ast::Ref(name) | Ast::RuntimeRef { name, .. } => {
            out.insert(name.clone());
        }
        _ => {}
    });
}

/// `patch` merged into `existing` (lang-core `mergeStatements`): a patch statement replaces the one of the same
/// name or is appended, `name = null` deletes one, and statements `root` no longer reaches are dropped
/// (`$variables` are kept).
pub fn merge_statements(existing: &str, patch: &str) -> String {
    let root_id = "root";
    let old = statements(existing);
    let new = statements(&strip_fences(patch));
    if old.is_empty() {
        return new.iter().map(|s| s.raw.as_str()).collect::<Vec<_>>().join("\n");
    }
    if new.is_empty() {
        return existing.to_owned();
    }
    let mut merged: HashMap<String, String> = HashMap::new();
    let mut asts: HashMap<String, Ast> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for stmt in old {
        if !merged.contains_key(&stmt.id) {
            order.push(stmt.id.clone());
        }
        merged.insert(stmt.id.clone(), stmt.raw);
        asts.insert(stmt.id, stmt.ast);
    }
    for stmt in new {
        if stmt.ast == Ast::Null {
            merged.remove(&stmt.id);
            asts.remove(&stmt.id);
            order.retain(|id| *id != stmt.id);
            continue;
        }
        if !merged.contains_key(&stmt.id) {
            order.push(stmt.id.clone());
        }
        merged.insert(stmt.id.clone(), stmt.raw);
        asts.insert(stmt.id, stmt.ast);
    }
    if asts.contains_key(root_id) {
        let mut reachable: HashSet<String> = HashSet::from([root_id.to_owned()]);
        let mut queue = vec![root_id.to_owned()];
        while let Some(id) = queue.pop() {
            let Some(ast) = asts.get(&id) else { continue };
            let mut found = HashSet::new();
            refs(ast, &mut found);
            for r in found {
                if !reachable.contains(&r) && asts.contains_key(&r) {
                    reachable.insert(r.clone());
                    queue.push(r);
                }
            }
        }
        for id in &order {
            if id.starts_with('$') {
                reachable.insert(id.clone());
            }
        }
        order.retain(|id| {
            let keep = reachable.contains(id);
            if !keep {
                merged.remove(id);
            }
            keep
        });
    }
    order.iter().filter_map(|id| merged.get(id).cloned()).collect::<Vec<_>>().join("\n")
}
