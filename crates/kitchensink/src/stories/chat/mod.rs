//! Fidelity stories for `horizon-chat` (cargo feature `chat`). Owned by the chat slice; see `crate::registry`.
//! Web previews: `horizon-ui/.design-sync/previews/<Comp>.tsx`. `DarkTheme` stories paint the dark
//! canvas themselves, as the web ones do; compare them with `--theme dark` only.
//!
//! Each file's owner adds its story constants inside its own block below.

mod composer;
pub(crate) mod fixtures;
mod messages;
mod thought;
mod usage;

use crate::registry::Story;

pub const STORIES: &[Story] = &[
    // --- messages (WcChat): ChatMessage, ChatThread, CodeBlock, Markdown, StreamedAnswer
    messages::MESSAGE_ASSISTANT_ANSWER,
    messages::MESSAGE_USER_TURN,
    messages::MESSAGE_STREAMING,
    messages::MESSAGE_ERROR_WITH_RETRY,
    messages::MESSAGE_DARK_THEME,
    messages::THREAD_CONVERSATION,
    messages::THREAD_ERROR_AND_TYPING,
    messages::THREAD_EMPTY_STATE,
    messages::THREAD_DARK_THEME,
    messages::THREAD_WITH_EXTRAS,
    messages::CODE_DEFAULT,
    messages::CODE_APPLY_AND_INSERT,
    messages::CODE_APPLIED,
    messages::CODE_DIFF,
    messages::CODE_SCROLL_AND_WRAP,
    messages::CODE_DARK_THEME,
    messages::MARKDOWN_ANSWER,
    messages::MARKDOWN_CODE_AND_STEPS,
    messages::MARKDOWN_TABLE,
    messages::MARKDOWN_DARK_THEME,
    messages::ANSWER_COMPLETED,
    messages::ANSWER_SHORT_WITH_CITATIONS,
    messages::ANSWER_FOLLOW_UPS_ONLY,
    messages::ANSWER_DARK_THEME,
    // --- thought.rs: ThoughtTrace, SelectionToolbar, InlineSuggestion
    thought::TRACE_STEPS_IN_PROGRESS,
    thought::TRACE_STEPS_SETTLED,
    thought::TRACE_REASONING,
    thought::TRACE_SEARCH,
    thought::TRACE_CODING,
    thought::TRACE_DARK_THEME,
    thought::TOOLBAR_ABOVE,
    thought::TOOLBAR_BELOW_WITH_SHORTCUTS,
    thought::TOOLBAR_PLAIN_ACTIONS,
    thought::TOOLBAR_DARK_THEME,
    thought::SUGGESTION_PENDING,
    thought::SUGGESTION_SINGLE,
    thought::SUGGESTION_SECOND_OF_THREE,
    thought::SUGGESTION_DARK_THEME,
    // --- composer.rs: PromptComposer, ModelPicker
    composer::COMPOSER_RESTING,
    composer::COMPOSER_WITH_ATTACHMENTS,
    composer::COMPOSER_SLASH_MENU,
    composer::COMPOSER_BUSY,
    composer::COMPOSER_PILL_AND_DISABLED,
    composer::COMPOSER_DARK_THEME,
    composer::PICKER_OPEN,
    composer::PICKER_TRIGGERS,
    composer::PICKER_BALANCED_SELECTED,
    composer::PICKER_DARK_THEME,
    // --- usage.rs: TokenUsage, ContextMeter, ContextTray
    usage::TOKEN_USAGE_TODAY,
    usage::TOKEN_USAGE_NEAR_BUDGET,
    usage::TOKEN_USAGE_NO_BUDGET,
    usage::TOKEN_USAGE_DARK_THEME,
    usage::CONTEXT_METER_DEFAULT,
    usage::CONTEXT_METER_LEVELS,
    usage::CONTEXT_METER_COMPACT,
    usage::CONTEXT_METER_COMPACT_BREAKDOWN,
    usage::CONTEXT_METER_DARK_THEME,
    usage::CONTEXT_TRAY_ROW,
    usage::CONTEXT_TRAY_GRID,
    usage::CONTEXT_TRAY_DARK_THEME,
];
