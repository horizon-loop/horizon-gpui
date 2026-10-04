//! `parse_ansi` / `AnsiParser`: the web `parseAnsi` semantics (SGR subset, dropped sequences, state across lines) and
//! streaming chunks that split lines and escape sequences.

use horizon_editor::{AnsiParser, TerminalLine, TerminalTone, parse_ansi};

/// `(text, tone, bold)` per segment.
fn pieces(line: &TerminalLine) -> Vec<(&str, Option<TerminalTone>, bool)> {
    line.pieces().map(|(text, s)| (text, s.tone, s.bold)).collect()
}

#[test]
fn web_story_sample() {
    let lines = parse_ansi(horizon_editor::demo::ANSI_SAMPLE);
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[0].text.as_ref(), "PASS InvoiceServiceTest");
    assert_eq!(pieces(&lines[0]), vec![("PASS", Some(TerminalTone::Success), true), (" InvoiceServiceTest", None, false)]);
    assert_eq!(lines[0].tone, Some(TerminalTone::Success));
    // `2` (dim) shows as muted.
    assert_eq!(pieces(&lines[1])[2], ("(12 ms)", Some(TerminalTone::Muted), false));
    assert_eq!(lines[1].tone, Some(TerminalTone::Danger));
    // 94 is bright blue → info; 90 is bright black → muted.
    assert_eq!(lines[3].tone, Some(TerminalTone::Info));
    assert_eq!(lines[4].tone, Some(TerminalTone::Muted));
}

#[test]
fn unstyled_lines_have_no_segments() {
    let lines = parse_ansi("plain\n\u{1b}[0mreset only\n");
    assert_eq!(lines.len(), 3, "a trailing newline gives a last empty line");
    assert!(lines.iter().all(|l| l.segments.is_empty() && l.tone.is_none()));
    assert_eq!(lines[1].text.as_ref(), "reset only");
}

#[test]
fn state_carries_across_lines() {
    let lines = parse_ansi("\u{1b}[32mgreen\nstill green\u{1b}[39m default\n\u{1b}[1mbold\u{1b}[22m normal");
    assert_eq!(pieces(&lines[1]), vec![("still green", Some(TerminalTone::Success), false), (" default", None, false)]);
    assert_eq!(pieces(&lines[2]), vec![("bold", None, true), (" normal", None, false)]);
}

#[test]
fn extended_colours_are_skipped_without_changing_the_tone() {
    let lines = parse_ansi("\u{1b}[31;38;5;208mred\u{1b}[0m \u{1b}[38;2;1;2;3;33myellow");
    assert_eq!(pieces(&lines[0])[0], ("red", Some(TerminalTone::Danger), false));
    assert_eq!(pieces(&lines[0])[2], ("yellow", Some(TerminalTone::Warning), false));
}

#[test]
fn other_sequences_are_dropped() {
    // OSC title (BEL), OSC hyperlink (ST), private CSI, cursor movement, charset select, italic (SGR 3).
    let raw = "\u{1b}]0;title\u{7}a\u{1b}]8;;https://x.dev\u{1b}\\b\u{1b}[?25lc\u{1b}[2Kd\u{1b}(Be\u{1b}[3mf";
    let lines = parse_ansi(raw);
    assert_eq!(lines[0].text.as_ref(), "abcdef");
    assert!(lines[0].segments.is_empty(), "italic is not understood, so nothing is styled");
}

#[test]
fn crlf_is_one_line_break() {
    let lines = parse_ansi("one\r\ntwo");
    assert_eq!(lines.iter().map(|l| l.text.as_ref()).collect::<Vec<_>>(), ["one", "two"]);
}

#[test]
fn streaming_chunks_equal_a_full_parse() {
    let full = "\u{1b}[1;32mPASS\u{1b}[0m a\n\u{1b}[31mFAIL b\nstill red\u{1b}[0m\n\u{1b}[94minfo\u{1b}[0m end";
    let expected = parse_ansi(full);
    // Split at every byte boundary that is a char boundary, including inside escapes and line breaks.
    for split in (0..=full.len()).filter(|i| full.is_char_boundary(*i)) {
        let mut parser = AnsiParser::new();
        let mut lines = parser.feed(&full[..split]);
        lines.extend(parser.feed(&full[split..]));
        lines.extend(parser.finish());
        assert_eq!(lines, expected, "split at {split}");
    }
}

#[test]
fn feed_holds_the_unterminated_tail() {
    let mut parser = AnsiParser::new();
    assert!(parser.feed("partial").is_empty());
    let lines = parser.feed(" line\nnext");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text.as_ref(), "partial line");
    assert_eq!(parser.finish().map(|l| l.text.to_string()), Some("next".into()));
    assert_eq!(parser.finish(), None);
}
