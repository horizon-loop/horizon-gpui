//! The code line model shared by [`crate::CodeEditor`] and [`crate::Minimap`] (web `lib/highlight.ts` `CodeLine`).

use gpui::SharedString;
use horizon_text::{DiffKind, HighlightedLine, Language, highlight};

/// A VCS gutter marker (web `CodeLine["marker"]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VcsMarker {
    Added,
    Modified,
    Deleted,
}

/// One displayed line: highlighted text plus the editor's per-line decorations (web `CodeLine`). The diff kind
/// lives on the highlighted line (`line.diff`): `Language::Diff` sets it, or [`CodeLine::diff`] does.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CodeLine {
    pub line: HighlightedLine,
    pub marker: Option<VcsMarker>,
    /// A ghost suggestion drawn after the text (italic, `fg-subtle`) with a "Tab to accept" chip.
    pub ghost: Option<SharedString>,
}

impl CodeLine {
    pub fn new(line: HighlightedLine) -> Self {
        CodeLine { line, marker: None, ghost: None }
    }

    /// An empty line holding only a ghost suggestion (web demo `{ tokens: [], ghost }`).
    pub fn ghost_only(ghost: impl Into<SharedString>) -> Self {
        CodeLine {
            line: HighlightedLine { text: "".into(), spans: Vec::new(), diff: None },
            marker: None,
            ghost: Some(ghost.into()),
        }
    }

    pub fn marker(mut self, marker: VcsMarker) -> Self {
        self.marker = Some(marker);
        self
    }

    pub fn diff(mut self, diff: DiffKind) -> Self {
        self.line.diff = Some(diff);
        self
    }

    pub fn ghost(mut self, ghost: impl Into<SharedString>) -> Self {
        self.ghost = Some(ghost.into());
        self
    }

    pub fn text(&self) -> &str {
        &self.line.text
    }
}

impl From<HighlightedLine> for CodeLine {
    fn from(line: HighlightedLine) -> Self {
        CodeLine::new(line)
    }
}

/// `code` highlighted as `language`, one [`CodeLine`] per line.
pub fn code_lines(code: &str, language: Language) -> Vec<CodeLine> {
    highlight(code, language).into_iter().map(CodeLine::new).collect()
}

/// Tab width in cells (web `TAB`, `[tab-size:4]`).
pub const TAB: usize = 4;

/// Width of `text` in character cells, tabs expanded to the next multiple of [`TAB`] (web `visualWidth`).
pub fn visual_width(text: &str) -> usize {
    text.chars().fold(0, |col, ch| if ch == '\t' { col + TAB - col % TAB } else { col + 1 })
}

/// `text` with tabs expanded to spaces, and a map from old byte offsets to new ones (GPUI text has no tab stops).
/// `None` when the text has no tab (the common case: no allocation).
pub(crate) fn expand_tabs(text: &str) -> Option<(String, Vec<u32>)> {
    if !text.contains('\t') {
        return None;
    }
    let mut out = String::with_capacity(text.len() + 8);
    let mut map = Vec::with_capacity(text.len() + 1);
    let mut col = 0;
    for ch in text.chars() {
        for _ in 0..ch.len_utf8() {
            map.push(out.len() as u32);
        }
        if ch == '\t' {
            let n = TAB - col % TAB;
            out.extend(std::iter::repeat_n(' ', n));
            col += n;
        } else {
            out.push(ch);
            col += 1;
        }
    }
    map.push(out.len() as u32);
    Some((out, map))
}
