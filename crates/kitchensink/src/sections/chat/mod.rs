//! Gallery sections for `horizon-chat` (cargo feature `chat`). Owned by the chat slice; see `crate::registry`.
//!
//! - `chat` (Messages & answers), `chat-thread` (Long thread: 500 messages + a streaming reply), `markdown` (Long
//!   markdown): see `messages.rs`.
//! - `thought` (Thinking & selection): ThoughtTrace, SelectionToolbar, InlineSuggestion.
//! - `composer` (Prompt composer): PromptComposer, ModelPicker.
//! - `ai-usage` (Context & usage): TokenUsage, ContextMeter, ContextTray.

mod composer;
mod messages;
mod thought;
mod usage;

use crate::registry::Section;

pub const SECTIONS: &[Section] = &[
    Section { id: "chat", title: "Messages & answers", build: messages::chat },
    Section { id: "chat-thread", title: "Long thread (500 messages)", build: messages::chat_thread },
    Section { id: "markdown", title: "Long markdown", build: messages::markdown },
    Section { id: "thought", title: "Thinking & selection", build: thought::build },
    Section { id: "composer", title: "Prompt composer", build: composer::build },
    Section { id: "ai-usage", title: "Context & usage", build: usage::build },
];
