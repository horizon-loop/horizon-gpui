//! HorizonUI editor: [`CodeEditor`], [`Minimap`], [`Terminal`] (web `shell/CodeEditor.tsx`, `Minimap.tsx`,
//! `Terminal.tsx`).
//!
//! - [`CodeEditor`] is an entity view: a virtualized, read-only code surface over `horizon-text` highlighting
//!   (`uniform_list` rows, guides and focus ring painted per frame by one canvas), with a breakpoint gutter, caret
//!   row, diffs, ghost suggestions, inline hints and an optional minimap. Edits go through
//!   [`CodeEditor::splice_lines`] (incremental re-highlight).
//! - [`Minimap`] is a stateless element: the overview is rasterized once per content into image tiles; a frame that
//!   only moves the viewport paints one quad and the visible tiles.
//! - [`Terminal`] is an entity view: a `list()` of ANSI-styled lines that follows the tail, a live input line on
//!   gpui-base's text engine and a sessions strip. [`parse_ansi`] / [`AnsiParser`] are the web `parseAnsi`.

mod ansi;
mod blink;
mod code_editor;
mod line;
pub mod demo;
mod minimap;
mod terminal;

pub use ansi::{AnsiParser, TerminalLine, TerminalSegment, TerminalTone, parse_ansi};
pub use code_editor::{CodeEditor, CodeEditorEvent, EditorFontSize, GUTTER_W, InlineHint};
pub use line::{CodeLine, TAB, VcsMarker, code_lines, visual_width};
pub use minimap::{MINIMAP_WIDTH, Minimap, PITCH, TILE_LINES};
pub use terminal::{Terminal, TerminalEvent, tone_color};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        AnsiParser, CodeEditor, CodeEditorEvent, CodeLine, EditorFontSize, Minimap, Terminal, TerminalEvent,
        TerminalLine, TerminalTone, VcsMarker, code_lines, parse_ansi,
    };
}
