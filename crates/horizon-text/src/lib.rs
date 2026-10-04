//! HorizonUI text: syntax highlighting and incremental markdown parsing (no UI components).
//!
//! - [`highlight`] / [`Highlighter`]: code → lines of [`SyntaxKind`] spans, re-highlighting edited lines only.
//! - [`MarkdownDoc`]: markdown → top-level [`Block`]s with stable ids; appends re-parse only the last block.
//! - [`cache`]: content-keyed caches ([`highlighted`], [`markdown`]) so re-rendering never recomputes.
//! - [`syntax`]: kinds → theme colours, lines and inlines → GPUI `TextRun`s.
//!
//! API guide for the chat, agents and editor crates: `README.md`.

pub mod cache;
pub mod highlight;
pub mod markdown;
pub mod shaped;
pub mod syntax;

pub use cache::{CacheStats, ContentCache, TextCache, highlighted, markdown, styled_code};
pub use highlight::{DiffKind, HighlightedLine, Highlighter, Language, LineState, Span, SyntaxKind, highlight, highlight_line};
pub use markdown::{
    TableAlign, Block, BlockId, BlockKind, BlockSplice, CodeFence, Inline, InlineRun, InlineStyle, List, ListItem,
    MarkdownDoc, Table, is_external_url, is_safe_url,
};
pub use shaped::{CodeText, ShapedLines};
pub use syntax::{InlineTheme, StyledCode, code_runs, diff_background, inline_runs, styled_code_from_lines, syntax_color};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        Block, BlockId, BlockKind, BlockSplice, CodeText, HighlightedLine, Highlighter, Inline, InlineTheme, Language,
        MarkdownDoc, StyledCode, SyntaxKind, code_runs, highlight, highlighted, inline_runs, styled_code, syntax_color,
    };
}
