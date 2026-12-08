//! OpenUI Lang without a UI toolkit: a Rust port of `@openuidev/lang-core` 1.3.0 (MIT, github.com/thesysdev/openui,
//! tag `@openuidev/lang-core@1.3.0`, commit `fa0fc41`), with upstream's Kotlin port (`packages/kotlin-lang`, tag
//! `1.3.0`, commit `340e50d`) as a second reading. Each module names the lang-core file it follows.
//!
//! Where it differs from lang-core:
//! - Values are typed ([`Value`]): an action plan is a [`Plan`] of typed [`Step`]s, so a data object with a `steps`
//!   list stays an object and keeps all its fields (a Blueprint flow), as lang-core keeps it.
//! - A plain list of actions in an action prop is data the component receives, with no error, as in lang-core (spec
//!   1.0, section 6.3).
//! - Strings are Rust strings: a lone UTF-16 surrogate escape (`"\uD800"`) reads as U+FFFD.
//! - `@Sort` compares text with a root-collation approximation (base letters, then accents, then case), not ICU.
//! - The `pattern` rule matches with `horizon-a2ui-core`'s ECMAScript regex subset; a pattern outside it passes,
//!   as an invalid `RegExp` does. The `url` rule approximates WHATWG `new URL`.
//! - OpenUI Cloud response bundles (`]]>openui:` markers, `openui-js` scripts) are not read: only OpenUI Lang.

pub mod ast;
pub mod builtins;
pub mod error;
pub mod evaluator;
pub mod expressions;
pub mod lexer;
pub mod library;
pub mod materialize;
pub mod merge;
pub mod parser;
pub mod queries;
pub mod rules;
pub mod serialize;
pub mod store;
pub mod validation;
pub mod value;

pub use ast::{Ast, RefType};
pub use error::{ErrorCode, ErrorSource, OpenUiError};
pub use evaluator::{EvalContext, Tree, evaluate, evaluate_root};
pub use library::Library;
pub use merge::merge_statements;
pub use parser::{MutationStatement, ParseResult, QueryStatement, StreamParser, parse};
pub use rules::{Rule, parse_structured_rules, validate};
pub use serialize::to_openui;
pub use store::Store;
pub use value::{Assign, Element, Obj, Plan, Step, Value};
