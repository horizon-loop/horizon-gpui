//! Inline code as the web draws it: `font-hz-mono text-hz-sm px-1`, 12px JetBrains Mono with 4px of fill on each side,
//! inside 12, 13 or 14px prose. A GPUI paragraph is one `StyledText`, and `TextRun` has no font size or padding, so a
//! code span would take the prose size (8–17% wider than the web's, and lines wrap differently) and could only be
//! padded with a space glyph of the prose font.
//!
//! "JetBrains Mono Inline" (14px prose) and "JetBrains Mono Inline 13" are JetBrains Mono Regular with `unitsPerEm`
//! raised from 1000 to 1167 (14 / 12) and 1083 (13 / 12), renamed, so a run at the paragraph's size draws the 12px
//! glyphs and advances. Each maps U+2005 to an empty glyph 333 units wide, which at that size is the web's 4px pad.
//! Generated with fontTools from `horizon-core/src/fonts/JetBrainsMono-Regular.ttf` (`head.unitsPerEm`, the name
//! table's IDs 1, 3, 4 and 6, and the `inlinepad` glyph: empty `glyf`, `hmtx` (333, 0), cmap U+2005 in the Unicode
//! subtables); OFL 1.1 (no reserved font name), licence beside the file.

use gpui::{App, Global, SharedString};
use std::borrow::Cow;

static INLINE_14_TTF: &[u8] = include_bytes!("fonts/JetBrainsMonoInline-Regular.ttf");
static INLINE_13_TTF: &[u8] = include_bytes!("fonts/JetBrainsMonoInline13-Regular.ttf");

/// The pad of an inline family: U+2005, 4px at the prose size it is scaled for.
const INLINE_PAD: &str = "\u{2005}";
/// The pad at 12px prose, in the prose font: Inter's third-em space (684 / 2048 em), 4.008px.
const SANS_PAD_12: &str = "\u{2004}";
/// The pad at other sizes, in the prose font: Inter's four-per-em space (0.25em, the 4px at 16px).
const SANS_PAD: &str = "\u{2005}";

/// How a code span is drawn in prose of a given size.
pub struct InlineCode {
    /// The family of the code and of its pads (registered by [`register_inline_fonts`]); `None`: the theme's mono at
    /// the prose size, pads in the prose font.
    pub family: Option<SharedString>,
    /// The text of each pad.
    pub pad: &'static str,
}

struct InlineMonoLoaded;

impl Global for InlineMonoLoaded {}

/// Code spans in `prose`-px text: the scaled family and its pad at 13 and 14px, the theme's mono with a 4px pad in
/// the prose font at 12px (code is the prose size there), and an approximation elsewhere.
pub fn inline_code(prose: f32) -> InlineCode {
    let family = if prose == 14. {
        "JetBrains Mono Inline"
    } else if prose == 13. {
        "JetBrains Mono Inline 13"
    } else {
        return InlineCode { family: None, pad: if prose == 12. { SANS_PAD_12 } else { SANS_PAD } };
    };
    InlineCode { family: Some(family.into()), pad: INLINE_PAD }
}

/// Registers the scaled inline-code families, once per app.
pub fn register_inline_fonts(cx: &mut App) {
    if cx.has_global::<InlineMonoLoaded>() {
        return;
    }
    // A failed registration falls back to the system's font substitution: never fatal for a paragraph.
    cx.text_system().add_fonts(vec![Cow::Borrowed(INLINE_14_TTF), Cow::Borrowed(INLINE_13_TTF)]).ok();
    cx.set_global(InlineMonoLoaded);
}
