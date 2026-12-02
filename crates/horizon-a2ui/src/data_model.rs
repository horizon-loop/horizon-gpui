//! A surface's data model: one JSON value addressed by JSON Pointers (RFC 6901), with upsert writes that create
//! missing containers, and watchers notified when the value at or around their path changes.

use serde_json::{Map, Value};

use crate::error::{A2uiError, Result};

/// The largest list index a write may create; past it a write fails instead of allocating a huge padded list.
pub const MAX_LIST_INDEX: usize = 10_000;

const FORBIDDEN_SEGMENTS: [&str; 3] = ["__proto__", "constructor", "prototype"];

/// `//a///b/` → `/a/b`, `` → `/`: empty segments are dropped.
pub fn normalize(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 1);
    for segment in path.split('/').filter(|segment| !segment.is_empty()) {
        out.push('/');
        out.push_str(segment);
    }
    if out.is_empty() {
        out.push('/');
    }
    out
}

/// Resolves `path` against the data context `context` (an absolute pointer). Absolute paths ignore the context;
/// `""` and `"."` are the context itself; `.` and `..` segments of relative paths step in place and up.
pub fn resolve(context: &str, path: &str) -> String {
    if path.starts_with('/') {
        return normalize(path);
    }
    let mut segments: Vec<&str> = context.split('/').filter(|segment| !segment.is_empty()).collect();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            segment => segments.push(segment),
        }
    }
    if segments.is_empty() { "/".into() } else { segments.iter().fold(String::new(), |acc, s| acc + "/" + s) }
}

/// The unescaped segments of a pointer (`~1` → `/`, then `~0` → `~`). Rejects forbidden segments and bad escapes.
pub fn segments(path: &str) -> Result<Vec<String>> {
    path.split('/')
        .filter(|segment| !segment.is_empty())
        .map(|raw| {
            let mut segment = String::with_capacity(raw.len());
            let mut chars = raw.chars();
            while let Some(c) = chars.next() {
                if c != '~' {
                    segment.push(c);
                    continue;
                }
                match chars.next() {
                    Some('0') => segment.push('~'),
                    Some('1') => segment.push('/'),
                    _ => return Err(A2uiError::data(format!("Invalid escape in JSON Pointer '{path}'"))),
                }
            }
            if FORBIDDEN_SEGMENTS.contains(&segment.as_str()) {
                return Err(A2uiError::data(format!("Forbidden path segment '{segment}' in '{path}'")));
            }
            Ok(segment)
        })
        .collect()
}

/// `0`, `1`, `42`; not `01`, `-1` or `+1`.
fn list_index(segment: &str) -> Option<usize> {
    let bytes = segment.as_bytes();
    let valid = !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit) && (bytes[0] != b'0' || bytes.len() == 1);
    if valid { segment.parse().ok() } else { None }
}

/// Reads `segments` from `root`. `null` counts as absent.
pub fn lookup<'a>(root: &'a Value, segments: &[String]) -> Option<&'a Value> {
    let mut current = root;
    for segment in segments {
        current = match current {
            Value::Object(map) => map.get(segment)?,
            Value::Array(list) => list.get(list_index(segment)?)?,
            _ => return None,
        };
    }
    (!current.is_null()).then_some(current)
}

pub type WatchId = u64;

struct Watcher {
    id: WatchId,
    segments: Vec<String>,
}

#[derive(Default)]
pub struct DataModel {
    root: Value,
    watchers: Vec<Watcher>,
    next_watch: WatchId,
}

impl DataModel {
    pub fn new(root: Value) -> Self {
        DataModel { root, watchers: Vec::new(), next_watch: 0 }
    }

    /// The whole model.
    pub fn root(&self) -> &Value {
        &self.root
    }

    /// The value at `path` (`None` when absent or `null`).
    pub fn get(&self, path: &str) -> Result<Option<&Value>> {
        Ok(lookup(&self.root, &segments(path)?))
    }

    /// Writes `value` at `path`, creating missing objects and lists on the way (a list when the next segment is an
    /// index). Returns the watchers whose value changed, in registration order.
    pub fn set(&mut self, path: &str, value: Value) -> Result<Vec<WatchId>> {
        let segments = segments(path)?;
        if lookup(&self.root, &segments) == Some(&value) || (value.is_null() && lookup(&self.root, &segments).is_none())
        {
            return Ok(Vec::new());
        }
        let before = self.snapshot_descendants(&segments);
        let slot = slot_for_write(&mut self.root, &segments, path)?;
        *slot = value;
        Ok(self.changed(&segments, before))
    }

    /// Removes the value at `path`: an object key is removed, a list item becomes `null` so later indices keep their
    /// meaning. Absent paths are a no-op.
    pub fn delete(&mut self, path: &str) -> Result<Vec<WatchId>> {
        let segments = segments(path)?;
        let Some((last, parents)) = segments.split_last() else {
            let changed = !matches!(&self.root, Value::Object(map) if map.is_empty());
            let before = self.snapshot_descendants(&segments);
            self.root = Value::Object(Map::new());
            return Ok(if changed { self.changed(&segments, before) } else { Vec::new() });
        };
        if lookup(&self.root, &segments).is_none() {
            return Ok(Vec::new());
        }
        let before = self.snapshot_descendants(&segments);
        let mut parent = &mut self.root;
        for segment in parents {
            parent = match parent {
                Value::Object(map) => map.get_mut(segment).expect("looked up"),
                Value::Array(list) => &mut list[list_index(segment).expect("looked up")],
                _ => unreachable!("looked up"),
            };
        }
        match parent {
            Value::Object(map) => {
                map.shift_remove(last);
            }
            Value::Array(list) => list[list_index(last).expect("looked up")] = Value::Null,
            _ => unreachable!("looked up"),
        }
        Ok(self.changed(&segments, before))
    }

    /// Watches `path`: [`DataModel::set`] and [`DataModel::delete`] report the id when the value there changes.
    pub fn watch(&mut self, path: &str) -> Result<WatchId> {
        let segments = segments(path)?;
        self.next_watch += 1;
        self.watchers.push(Watcher { id: self.next_watch, segments });
        Ok(self.next_watch)
    }

    pub fn unwatch(&mut self, id: WatchId) {
        self.watchers.retain(|watcher| watcher.id != id);
    }

    /// Detaches every watcher.
    pub fn dispose(&mut self) {
        self.watchers.clear();
    }

    /// The values of the watchers strictly below `segments`, before a write.
    fn snapshot_descendants(&self, segments: &[String]) -> Vec<(WatchId, Option<Value>)> {
        self.watchers
            .iter()
            .filter(|watcher| watcher.segments.len() > segments.len() && watcher.segments.starts_with(segments))
            .map(|watcher| (watcher.id, lookup(&self.root, &watcher.segments).cloned()))
            .collect()
    }

    /// After a write that changed the value at `segments`: the watchers at it and above it, and those below it whose
    /// value differs from `before`.
    fn changed(&self, segments: &[String], before: Vec<(WatchId, Option<Value>)>) -> Vec<WatchId> {
        self.watchers
            .iter()
            .filter(|watcher| {
                if segments.starts_with(&watcher.segments) {
                    return true;
                }
                before
                    .iter()
                    .find(|(id, _)| *id == watcher.id)
                    .is_some_and(|(_, old)| old.as_ref() != lookup(&self.root, &watcher.segments))
            })
            .map(|watcher| watcher.id)
            .collect()
    }
}

/// The slot `segments` names, creating containers (and padding lists with `null`) on the way. Checks the whole walk
/// first, so a refused write changes nothing.
fn slot_for_write<'a>(root: &'a mut Value, segments: &[String], path: &str) -> Result<&'a mut Value> {
    check_write(root, segments, path)?;
    let mut current = root;
    for segment in segments {
        if current.is_null() {
            *current = if list_index(segment).is_some() { Value::Array(Vec::new()) } else { Value::Object(Map::new()) };
        }
        current = match current {
            Value::Object(map) => map.entry(segment.clone()).or_insert(Value::Null),
            Value::Array(list) => {
                let position = list_index(segment).expect("checked");
                if list.len() <= position {
                    list.resize(position + 1, Value::Null);
                }
                &mut list[position]
            }
            _ => unreachable!("checked"),
        };
    }
    Ok(current)
}

fn check_write(root: &Value, segments: &[String], path: &str) -> Result<()> {
    let mut current = Some(root);
    for segment in segments {
        // A missing or null value becomes a list when the segment is an index, else an object.
        let as_list = match current {
            None | Some(Value::Null) => list_index(segment).is_some(),
            Some(Value::Array(_)) => true,
            Some(Value::Object(_)) => false,
            Some(_) => {
                let message = format!("Cannot set path '{path}': a value on the way is not a container");
                return Err(A2uiError::data(message));
            }
        };
        if !as_list {
            current = current.and_then(|value| value.get(segment.as_str()));
            continue;
        }
        let Some(position) = list_index(segment) else {
            let message = format!("Cannot set path '{path}': non-numeric segment '{segment}' in a list");
            return Err(A2uiError::data(message));
        };
        if position > MAX_LIST_INDEX {
            let message = format!("Cannot set path '{path}': list index {position} exceeds {MAX_LIST_INDEX}");
            return Err(A2uiError::data(message));
        }
        current = current.and_then(|value| value.get(position));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resolves_relative_paths() {
        assert_eq!(resolve("/user", "name"), "/user/name");
        assert_eq!(resolve("/user/", ""), "/user");
        assert_eq!(resolve("/", "."), "/");
        assert_eq!(resolve("/a/b", "../c"), "/a/c");
        assert_eq!(resolve("/a", "/x//y/"), "/x/y");
    }

    #[test]
    fn upserts_and_notifies() {
        let mut model = DataModel::new(json!({"items": ["a"]}));
        let items = model.watch("/items").unwrap();
        let second = model.watch("/items/1").unwrap();
        assert_eq!(model.set("/items/1", json!("b")).unwrap(), vec![items, second]);
        assert_eq!(model.set("/items/1", json!("b")).unwrap(), Vec::<WatchId>::new());
        assert!(model.set("/items/x", json!(1)).unwrap_err().message.contains("non-numeric segment"));
        assert_eq!(model.delete("/items/0").unwrap(), vec![items]);
        assert_eq!(model.root(), &json!({"items": [null, "b"]}));
    }
}
