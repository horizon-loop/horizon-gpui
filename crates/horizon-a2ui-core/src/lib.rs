//! A2UI 1.0 for HorizonUI without a UI toolkit: an agent sends a flat list of components from a catalog plus a data
//! model; [`MessageProcessor`] applies the agent's messages (`createSurface`, `updateComponents`, `updateDataModel`,
//! `deleteSurface`, `callRendererFunction`, `agentFunctionResponse`), evaluates bindings (`{"@path"}`), function calls
//! (`{"@call"}`, run locally or routed to the agent), checks and actions, and queues renderer → agent messages.
//!
//! A renderer draws the resolved components with its own toolkit: `horizon-a2ui` with GPUI, `horizon-a2ui-tui` in a
//! terminal.
//!
//! ```
//! use horizon_a2ui_core::MessageProcessor;
//!
//! let mut processor = MessageProcessor::default();
//! let errors = processor.process_str(r#"{"version":"1.0","createSurface":{"surfaceId":"main","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"}}"#);
//! assert!(errors.is_empty());
//! assert!(processor.surface("main").is_some());
//! ```

pub mod catalog;
pub mod data_model;
pub mod error;
pub mod eval;
pub mod expression;
pub mod functions;
pub mod locale;
pub mod message;
pub mod processor;
pub mod regex_subset;
pub mod resolve;

/// The JSON types messages are built from, so hosts need no separate `serde_json` dependency.
pub use serde_json;

pub use catalog::{BASIC_CATALOG_ID, Catalog, HORIZON_CATALOG_ID};
pub use error::{A2uiError, ErrorKind};
pub use eval::{Effect, Mode, Scope};
pub use message::{ActionEvent, AgentMessage, RendererMessage};
pub use processor::{MessageProcessor, Surface, ValidationConfig};
pub use resolve::{Accessibility, Resolved};
