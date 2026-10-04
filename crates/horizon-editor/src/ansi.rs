//! Terminal output model and ANSI parsing (web `shell/Terminal.tsx`: `TerminalLine`, `TerminalSegment`,
//! `parseAnsi`).
//!
//! Understood SGR codes: 0 reset, 1 bold, 2 dim, 22 normal intensity, 39 default foreground, 30-37 and 90-97
//! foreground colours (black maps to muted, white to default); the sub-parameters of 38 and 48 (256-colour,
//! truecolour) are skipped without changing the tone. Every other sequence (other SGR codes such as italic and
//! underline, private or unknown CSI, OSC, charset selects) is dropped. State carries across lines, and with
//! [`AnsiParser`] across streamed chunks. Output is plain data only: nothing is ever interpreted as markup.

use gpui::SharedString;

/// Web `TerminalTone`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TerminalTone {
    #[default]
    Default,
    Muted,
    Success,
    Warning,
    Danger,
    Info,
    Accent,
}

/// One styled run of a line's text (web `TerminalSegment`), as a byte range into [`TerminalLine::text`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TerminalSegment {
    pub start: u32,
    pub end: u32,
    pub tone: Option<TerminalTone>,
    pub bold: bool,
}

/// One output line (web `TerminalLine`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TerminalLine {
    /// The plain text (escapes removed).
    pub text: SharedString,
    /// The line's colour; with segments, the first toned segment's tone.
    pub tone: Option<TerminalTone>,
    /// Shows the prompt glyph and cwd before the text (a typed command).
    pub prompt: bool,
    /// Styled runs tiling `text`; empty for an unstyled line.
    pub segments: Vec<TerminalSegment>,
}

impl TerminalLine {
    pub fn new(text: impl Into<SharedString>) -> Self {
        TerminalLine { text: text.into(), ..Default::default() }
    }

    /// A typed command: prompt glyph and cwd before the text.
    pub fn command(text: impl Into<SharedString>) -> Self {
        TerminalLine { text: text.into(), prompt: true, ..Default::default() }
    }

    pub fn tone(mut self, tone: TerminalTone) -> Self {
        self.tone = Some(tone);
        self
    }

    pub fn prompt(mut self, prompt: bool) -> Self {
        self.prompt = prompt;
        self
    }

    /// `(text, segment)` per styled run.
    pub fn pieces(&self) -> impl Iterator<Item = (&str, &TerminalSegment)> + '_ {
        self.segments.iter().map(|s| (&self.text[s.start as usize..s.end as usize], s))
    }
}

/// Web `SGR_COLOR`.
fn sgr_color(code: u32) -> Option<TerminalTone> {
    Some(match code {
        30 => TerminalTone::Muted,
        31 => TerminalTone::Danger,
        32 => TerminalTone::Success,
        33 => TerminalTone::Warning,
        34 | 36 => TerminalTone::Info,
        35 => TerminalTone::Accent,
        37 => TerminalTone::Default,
        _ => return None,
    })
}

/// An escape sequence at the start of `b` (which starts with ESC): its length, and the SGR parameters when it is a
/// plain `ESC [ params m` (no intermediates, parameters only digits, `;` and `:`). The web `ESCAPE` regex, longest
/// forms first; `None` when ESC starts no sequence (it then stays in the text, as in the web).
fn escape(b: &[u8]) -> Option<(usize, Option<&[u8]>)> {
    debug_assert_eq!(b[0], 0x1b);
    let Some(&next) = b.get(1) else { return Some((1, None)) };
    // OSC: up to BEL, ST (ESC \) or the end of input; an ESC not followed by `\` is content.
    if next == b']' {
        let mut i = 2;
        while i < b.len() {
            match b[i] {
                0x07 => return Some((i + 1, None)),
                0x1b if b.get(i + 1) == Some(&b'\\') => return Some((i + 2, None)),
                _ => i += 1,
            }
        }
        return Some((b.len(), None));
    }
    // CSI: parameter bytes 0x30-0x3f, intermediates 0x20-0x2f, a final byte 0x40-0x7e.
    if next == b'[' {
        let mut i = 2;
        while i < b.len() && (0x30..=0x3f).contains(&b[i]) {
            i += 1;
        }
        let params = &b[2..i];
        let inter = i;
        while i < b.len() && (0x20..=0x2f).contains(&b[i]) {
            i += 1;
        }
        if let Some(&fin) = b.get(i)
            && (0x40..=0x7e).contains(&fin)
        {
            let sgr = fin == b'm'
                && i == inter
                && params.iter().all(|c| c.is_ascii_digit() || *c == b';' || *c == b':');
            return Some((i + 1, sgr.then_some(params)));
        }
        // No final byte: `ESC [` alone is a two-byte escape (below).
    }
    // nF escapes (charset selects, `ESC ( B`): intermediates then a final 0x30-0x7e.
    if (0x20..=0x2f).contains(&next) {
        let mut i = 1;
        while i < b.len() && (0x20..=0x2f).contains(&b[i]) {
            i += 1;
        }
        if let Some(&fin) = b.get(i)
            && (0x30..=0x7e).contains(&fin)
        {
            return Some((i + 1, None));
        }
    }
    if (0x30..=0x7e).contains(&next) {
        return Some((2, None));
    }
    None
}

/// A streaming ANSI parser: SGR state carries across lines and chunks; a line is complete at `\n` (`\r\n` too).
#[derive(Clone, Debug, Default)]
pub struct AnsiParser {
    tone: Option<TerminalTone>,
    bold: bool,
    dim: bool,
    /// The unterminated tail of the last chunk.
    pending: String,
}

impl AnsiParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds a chunk; returns the lines it completed. The text after the last `\n` waits for the next chunk (or
    /// [`AnsiParser::finish`]).
    pub fn feed(&mut self, chunk: &str) -> Vec<TerminalLine> {
        let mut out = Vec::new();
        let mut rest = chunk;
        while let Some(nl) = rest.find('\n') {
            let (head, tail) = (&rest[..nl], &rest[nl + 1..]);
            if self.pending.is_empty() {
                out.push(self.line(head.strip_suffix('\r').unwrap_or(head)));
            } else {
                let mut raw = std::mem::take(&mut self.pending);
                raw.push_str(head);
                out.push(self.line(raw.strip_suffix('\r').unwrap_or(&raw)));
            }
            rest = tail;
        }
        self.pending.push_str(rest);
        out
    }

    /// The pending unterminated line, if any text is waiting.
    pub fn finish(&mut self) -> Option<TerminalLine> {
        if self.pending.is_empty() {
            return None;
        }
        let raw = std::mem::take(&mut self.pending);
        Some(self.line(&raw))
    }

    /// Parses one raw line (no `\n`) in the current state, updating it.
    pub fn line(&mut self, raw: &str) -> TerminalLine {
        let b = raw.as_bytes();
        let mut text = String::with_capacity(raw.len());
        let mut segments: Vec<TerminalSegment> = Vec::new();
        let mut last = 0;
        let mut i = 0;
        while i < b.len() {
            if b[i] != 0x1b {
                i += 1;
                continue;
            }
            let Some((len, sgr)) = escape(&b[i..]) else {
                i += 1;
                continue;
            };
            self.push(&mut text, &mut segments, &raw[last..i]);
            if let Some(params) = sgr {
                self.apply(params);
            }
            i += len;
            last = i;
        }
        self.push(&mut text, &mut segments, &raw[last..]);
        let tone = segments.iter().find_map(|s| s.tone);
        let styled = segments.iter().any(|s| s.tone.is_some() || s.bold);
        if !styled {
            segments.clear();
        }
        TerminalLine { text: text.into(), tone, prompt: false, segments }
    }

    fn push(&self, text: &mut String, segments: &mut Vec<TerminalSegment>, chunk: &str) {
        if chunk.is_empty() {
            return;
        }
        let start = text.len() as u32;
        text.push_str(chunk);
        let tone = if self.dim { Some(TerminalTone::Muted) } else { self.tone };
        segments.push(TerminalSegment { start, end: text.len() as u32, tone, bold: self.bold });
    }

    fn apply(&mut self, params: &[u8]) {
        // Web: `params === "" ? ["0"] : params.split(";")`, and `Number("")` is 0.
        let params = std::str::from_utf8(params).unwrap_or("");
        let list: Vec<&str> = params.split(';').collect();
        let mut i = 0;
        while i < list.len() {
            let p = list[i];
            i += 1;
            if p.contains(':') {
                continue;
            }
            let code: u32 = if p.is_empty() { 0 } else { p.parse().unwrap_or(u32::MAX) };
            if code == 38 || code == 48 {
                i += match list.get(i) {
                    Some(&"5") => 2,
                    Some(&"2") => 4,
                    _ => 0,
                };
                continue;
            }
            match code {
                0 => {
                    self.tone = None;
                    self.bold = false;
                    self.dim = false;
                }
                1 => self.bold = true,
                2 => self.dim = true,
                22 => {
                    self.bold = false;
                    self.dim = false;
                }
                39 => self.tone = None,
                _ => {
                    if let Some(tone) = sgr_color(code).or_else(|| code.checked_sub(60).and_then(sgr_color)) {
                        self.tone = Some(tone);
                    }
                }
            }
        }
    }
}

/// Web `parseAnsi`: every line of `s` (split on `\n` / `\r\n`, so a trailing newline gives a last empty line).
pub fn parse_ansi(s: &str) -> Vec<TerminalLine> {
    let mut parser = AnsiParser::new();
    s.split('\n').map(|raw| parser.line(raw.strip_suffix('\r').unwrap_or(raw))).collect()
}
