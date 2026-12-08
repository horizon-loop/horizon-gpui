//! The state store: `$variables` and form fields by name (lang-core `runtime/store.ts`).

use std::collections::HashSet;

use super::value::{Obj, Value};

/// Reactive state: insertion-ordered, with declared defaults that a later parse may still replace.
#[derive(Clone, Debug, Default)]
pub struct Store {
    state: Obj,
    /// Keys still holding their declared default.
    pristine: HashSet<String>,
}

impl Store {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.state.get(name)
    }

    /// The current state.
    pub fn snapshot(&self) -> &Obj {
        &self.state
    }

    /// Sets `name`; `pristine` restores a declared default a later parse may replace. Returns whether the state
    /// changed (an equal value, or an object with the same members, is no change).
    pub fn set(&mut self, name: &str, value: Value, pristine: bool) -> bool {
        if pristine {
            self.pristine.insert(name.to_owned());
        } else {
            self.pristine.remove(name);
        }
        if let Some(existing) = self.state.get(name) {
            if existing.same(&value) {
                return false;
            }
            if let (Value::Obj(a), Value::Obj(b)) = (existing, &value)
                && a.len() == b.len()
                && b.iter().all(|(k, v)| a.get(k).is_some_and(|e| e.same(v)))
            {
                return false;
            }
        }
        self.state.insert(name, value);
        true
    }

    /// Adopts declared defaults and restored state: restored values win and stay, a default replaces only a value
    /// still pristine, and no key is ever removed (declarations can briefly disappear while streaming). Returns
    /// whether the state changed.
    pub fn initialize(&mut self, defaults: &Obj, persisted: &Obj) -> bool {
        let mut changed = false;
        for (key, value) in persisted.iter() {
            self.pristine.remove(key);
            if self.state.get(key).is_none_or(|v| !v.same(value)) {
                self.state.insert(key.clone(), value.clone());
                changed = true;
            }
        }
        for (key, value) in defaults.iter() {
            match self.state.get(key) {
                None => {
                    self.state.insert(key.clone(), value.clone());
                    self.pristine.insert(key.clone());
                    changed = true;
                }
                // Defaults from a new parse are new values; an equal one keeps the stored value.
                Some(current) if self.pristine.contains(key) && !current.same(value) && current != value => {
                    self.state.insert(key.clone(), value.clone());
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }
}
