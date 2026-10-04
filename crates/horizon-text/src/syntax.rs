//! Colours and text runs: [`SyntaxKind`] → the theme's `syn-*` tokens (web `SYNTAX_CLASS`), and highlighted lines /
//! markdown inlines → GPUI [`TextRun`]s for `StyledText::with_runs`.

use crate::highlight::{DiffKind, HighlightedLine, SyntaxKind};
use crate::markdown::{Inline, InlineStyle};
use gpui::{Font, FontStyle, FontWeight, Hsla, StrikethroughStyle, TextRun, px};
use horizon_core::Colors;

/// The theme colour of a syntax kind (`plain` → `fg`).
pub fn syntax_color(kind: SyntaxKind, colors: &Colors) -> Hsla {
    match kind {
        SyntaxKind::Plain => colors.fg,
        SyntaxKind::Keyword => colors.syn_keyword,
        SyntaxKind::String => colors.syn_string,
        SyntaxKind::Number => colors.syn_number,
        SyntaxKind::Comment => colors.syn_comment,
        SyntaxKind::Doc => colors.syn_doc,
        SyntaxKind::Function => colors.syn_function,
        SyntaxKind::Type => colors.syn_type,
        SyntaxKind::Constant => colors.syn_constant,
        SyntaxKind::Field => colors.syn_field,
        SyntaxKind::Annotation => colors.syn_annotation,
        SyntaxKind::Operator => colors.syn_operator,
        SyntaxKind::Tag => colors.syn_tag,
    }
}

/// A diff line's row fill (web `DIFF_LINE`: `success-tint` / `danger-tint`).
pub fn diff_background(kind: DiffKind, colors: &Colors) -> Hsla {
    match kind {
        DiffKind::Added => colors.success_tint,
        DiffKind::Removed => colors.danger_tint,
    }
}

/// One run per span of `line`, in `font` (the mono font), coloured by kind.
pub fn code_runs(line: &HighlightedLine, font: &Font, colors: &Colors) -> Vec<TextRun> {
    line.spans
        .iter()
        .map(|span| TextRun {
            len: span.len(),
            font: font.clone(),
            color: syntax_color(span.kind, colors),
            background_color: None,
            underline: None,
            strikethrough: None,
        })
        .collect()
}

/// A block of highlighted code as one text (lines joined with `\n`) and runs covering it, for one `StyledText`.
#[derive(Clone, Debug)]
pub struct StyledCode {
    pub text: gpui::SharedString,
    pub runs: Vec<TextRun>,
    pub line_count: usize,
}

/// Joins `lines` into one [`StyledCode`]: each newline joins the run before it (no extra run per line).
pub fn styled_code_from_lines(lines: &[HighlightedLine], font: &Font, colors: &Colors) -> StyledCode {
    let mut text = String::with_capacity(lines.iter().map(|l| l.text.len() + 1).sum());
    let mut runs: Vec<TextRun> = Vec::with_capacity(lines.iter().map(|l| l.spans.len()).sum());
    for (ix, line) in lines.iter().enumerate() {
        if ix > 0 {
            text.push('\n');
            match runs.last_mut() {
                Some(run) => run.len += 1,
                None => runs.push(plain_run(1, font, colors)),
            }
        }
        text.push_str(&line.text);
        for span in &line.spans {
            let color = syntax_color(span.kind, colors);
            match runs.last_mut() {
                Some(run) if run.color == color => run.len += span.len(),
                _ => runs.push(TextRun { color, ..plain_run(span.len(), font, colors) }),
            }
        }
    }
    StyledCode { text: text.into(), runs, line_count: lines.len() }
}

fn plain_run(len: usize, font: &Font, colors: &Colors) -> TextRun {
    TextRun { len, font: font.clone(), color: colors.fg, background_color: None, underline: None, strikethrough: None }
}

/// Fonts and colours for [`inline_runs`].
#[derive(Clone, Debug)]
pub struct InlineTheme {
    /// Body font (sans, regular).
    pub font: Font,
    /// Code spans (mono).
    pub mono: Font,
    pub color: Hsla,
    /// Code span text and fill (web `bg-hz-inset`).
    pub code_color: Hsla,
    pub code_background: Hsla,
    /// Links (web `text-hz-accent-fg`).
    pub link: Hsla,
}

impl InlineTheme {
    /// The web Markdown look from the theme: `fg` text, `inset` code fill, `accent-fg` links.
    pub fn new(sans: impl Into<gpui::SharedString>, mono: impl Into<gpui::SharedString>, colors: &Colors) -> Self {
        InlineTheme {
            font: gpui::font(sans),
            mono: gpui::font(mono),
            color: colors.fg,
            code_color: colors.fg,
            code_background: colors.inset,
            link: colors.accent_fg,
        }
    }
}

/// One run per inline run: bold → semibold (web `font-semibold`), italic, strikethrough, code → mono on the code
/// fill, links in the link colour.
pub fn inline_runs(inline: &Inline, theme: &InlineTheme) -> Vec<TextRun> {
    inline
        .runs
        .iter()
        .map(|run| {
            let InlineStyle { bold, italic, strike, code } = run.style;
            let mut font = if code { theme.mono.clone() } else { theme.font.clone() };
            if bold {
                font.weight = FontWeight::SEMIBOLD;
            }
            if italic {
                font.style = FontStyle::Italic;
            }
            let color = if run.link.is_some() {
                theme.link
            } else if code {
                theme.code_color
            } else {
                theme.color
            };
            TextRun {
                len: run.len(),
                font,
                color,
                background_color: code.then_some(theme.code_background),
                underline: None,
                strikethrough: strike.then_some(StrikethroughStyle { thickness: px(1.), color: Some(color) }),
            }
        })
        .collect()
}
