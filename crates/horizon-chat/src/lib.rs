//! HorizonUI chat: chat and assistant-answer components, and the shared AI types, formats and looks that
//! `horizon-agents` builds on.

pub mod look;
pub mod types;

mod chat_message;
mod chat_thread;
mod chips;
mod code_block;
mod context_meter;
mod context_tray;
mod fonts;
mod inline_suggestion;
mod markdown;
mod model_picker;
mod prompt_composer;
mod selection_toolbar;
mod streamed_answer;
mod thought_trace;
mod token_usage;
mod tool_calls;

pub use chips::{AttachmentChip, CARET_H, CARET_W, Caret, SourceChip, caret_bar, citation_chip};
pub use fonts::{InlineCode, inline_code, register_inline_fonts};
pub use tool_calls::{render_tool_calls, set_tool_calls_renderer};
pub use types::{
    AgentState, Attachment, Changes, ChatMessageData, ChatRole, PlanItem, PlanStatus, ResultKind, SessionItem, Source,
    StepState, ThoughtStatus, ThoughtStep, ThoughtTraceData, ThoughtVariant, ToolRunData, ToolRunStatus, format_tokens,
    is_external_url,
};

// Component modules written in parallel; their public items are re-exported whole.
#[allow(unused_imports)]
pub use {
    chat_message::*, chat_thread::*, code_block::*, context_meter::*, context_tray::*, inline_suggestion::*,
    markdown::*, model_picker::*, prompt_composer::*, selection_toolbar::*, streamed_answer::*, thought_trace::*,
    token_usage::*,
};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    #[allow(unused_imports)]
    pub use crate::{
        chat_message::*, chat_thread::*, code_block::*, context_meter::*, context_tray::*, inline_suggestion::*,
        markdown::*, model_picker::*, prompt_composer::*, selection_toolbar::*, streamed_answer::*, thought_trace::*,
        token_usage::*,
    };
    pub use crate::{
        AgentState, Attachment, AttachmentChip, Caret, Changes, ChatMessageData, ChatRole, PlanItem, PlanStatus,
        ResultKind, SessionItem, Source, SourceChip, StepState, ThoughtStatus, ThoughtStep, ThoughtTraceData,
        ThoughtVariant, ToolRunData, ToolRunStatus, format_tokens, is_external_url,
    };
}
