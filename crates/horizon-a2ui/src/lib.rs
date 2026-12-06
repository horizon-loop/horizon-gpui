//! A2UI 1.0 for HorizonUI on GPUI: an agent sends a flat list of components from a catalog plus a data model, and
//! this crate draws them with HorizonUI components and sends the user's actions back.
//!
//! - [`MessageProcessor`]: the protocol core, from `horizon-a2ui-core` (no GPUI). Applies agent messages (`createSurface`, `updateComponents`,
//!   `updateDataModel`, `deleteSurface`, `callRendererFunction`, `agentFunctionResponse`), evaluates bindings
//!   (`{"@path"}`), function calls (`{"@call"}`, run locally or routed to the agent), checks and actions, and queues
//!   renderer → agent messages.
//! - [`A2uiSession`] / [`A2uiSurface`]: the GPUI side. A session entity owns the processor and forwards outbound
//!   messages to the host's [`A2uiHost`]; a surface view draws one surface with the HorizonUI renderers for the
//!   Basic Catalog and the HorizonUI catalog.
//!
//! ```ignore
//! struct Agent;
//! impl A2uiHost for Agent {
//!     fn send(&self, message: RendererMessage, _cx: &mut App) { transport.send(message.to_json()) }
//! }
//! let session = cx.new(|_| A2uiSession::new(MessageProcessor::default(), Rc::new(Agent)));
//! session.update(cx, |session, cx| session.process_str(jsonl, cx));
//! let view = cx.new(|cx| A2uiSurface::new(session.clone(), "main", cx));
//! ```

// The protocol core lives in `horizon-a2ui-core` (no GPUI); its modules are re-exported here so every
// `horizon_a2ui::processor::…` path keeps working.
pub use horizon_a2ui_core::{
    catalog, data_model, error, eval, expression, functions, locale, message, processor, regex_subset, resolve,
};
pub mod render;

/// The JSON types messages are built from, so hosts need no separate `serde_json` dependency.
pub use horizon_a2ui_core::serde_json;

pub use catalog::{BASIC_CATALOG_ID, Catalog, HORIZON_CATALOG_ID};
pub use error::{A2uiError, ErrorKind};
pub use eval::{Effect, Mode, Scope};
pub use message::{ActionEvent, AgentMessage, RendererMessage};
pub use processor::{MessageProcessor, Surface, ValidationConfig};
pub use render::{A2uiHost, A2uiSession, A2uiSurface};
pub use resolve::{Accessibility, Resolved};
