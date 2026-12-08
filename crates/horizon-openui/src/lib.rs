//! OpenUI Lang for HorizonUI on GPUI: a model writes a UI as an OpenUI Lang program
//! (<https://www.openui.com/docs/openui-lang>, spec 1.0) with HorizonUI's component library, and this crate parses it
//! natively, evaluates it, and draws it with the HorizonUI renderers `horizon-a2ui` draws A2UI surfaces with.
//!
//! - [`lang`]: the parser and runtime without GPUI, a Rust port of `@openuidev/lang-core` 1.3.0 (lexer, statement
//!   splitter, expressions, materializer, schema checks, evaluator, store, validation rules, queries, edit merge).
//! - [`Runtime`]: one message's text, state, forms, actions, queries and errors, without GPUI.
//! - [`OpenUiSession`] / [`OpenUiSurface`]: the GPUI side. A session entity owns the runtime and forwards action
//!   events, state and errors to the host's [`OpenUiHost`] and tool calls to its [`OpenUiTools`]; a surface view draws
//!   it.
//! - [`library`]: HorizonUI's component library, `openui/library.json` from horizon-ui (67 components, root
//!   `Column`): what the backend builds the model's system prompt from.
//!
//! The library is the web's (`@horizonloop/a2ui/openui`), so a reply draws the same on the web and here, and the host
//! sees the same events: a press of an action prop is labelled `<Component>.<prop>` (plus ` <JSON args>` for an
//! item's action, `Tree.onNodeClick {"nodeId":"src"}`); a two-way prop set to a literal is the state field
//! `<statement>.<prop>`; an input's validation rules show their first failing rule once the user has changed it.
//!
//! ```ignore
//! struct Agent;
//! impl OpenUiHost for Agent {
//!     fn action(&self, event: ActionEvent, _cx: &mut App) { chat.send(event.human_friendly_message) }
//! }
//! let session = cx.new(|_| OpenUiSession::new(horizon_openui::library()).with_host(Rc::new(Agent)));
//! // as the reply streams in, and once more with `false` when it ends:
//! session.update(cx, |session, cx| session.update(&reply_so_far, true, cx));
//! let view = cx.new(|cx| OpenUiSurface::new(session.clone(), cx));
//! ```

pub mod lang;
pub mod render;
pub mod runtime;

pub use lang::queries::{ToolCall, ToolFailure};
pub use lang::{Library, OpenUiError};
pub use render::{OpenUiHost, OpenUiSession, OpenUiSurface, OpenUiTools};
pub use runtime::{ActionEvent, Runtime};

/// HorizonUI's OpenUI library spec as JSON text: horizon-ui's `openui/library.json`, the web library's `toSpec()`.
pub const LIBRARY_JSON: &str = include_str!("../fixtures/library.json");

/// HorizonUI's component library: [`LIBRARY_JSON`] as the parser's library.
pub fn library() -> Library {
    thread_local! {
        static LIBRARY: Library = Library::from_spec_str(LIBRARY_JSON).expect("library.json is a library spec");
    }
    LIBRARY.with(Clone::clone)
}
