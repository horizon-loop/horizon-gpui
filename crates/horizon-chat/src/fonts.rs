//! "JetBrains Mono Inline": JetBrains Mono Regular with `unitsPerEm` raised from 1000 to 1167 (14 / 12), renamed.
//! At 14px it draws exactly as JetBrains Mono at 12px.
//!
//! Why: web inline code is `font-hz-mono text-hz-sm` (12px) inside `text-hz-md` (14px) prose. A GPUI paragraph is
//! one `StyledText`, and `TextRun` has no font size, so a code span would be 14px mono: ~17% wider, and lines wrap
//! differently from the web. A run in this family at the paragraph's 14px matches the 12px glyphs and advances.
//! Generated with fontTools (`head.unitsPerEm` and the name table only); OFL 1.1 (no reserved font name), licence
//! beside the file.

use gpui::{App, Global};
use std::borrow::Cow;

/// The family name of the scaled inline-code font (for 14px prose).
pub(crate) const INLINE_MONO: &str = "JetBrains Mono Inline";
/// The prose size the inline font is scaled for (`text-hz-md`).
pub(crate) const INLINE_MONO_PROSE: f32 = 14.;

static INLINE_MONO_TTF: &[u8] = include_bytes!("fonts/JetBrainsMonoInline-Regular.ttf");

struct InlineMonoLoaded;

impl Global for InlineMonoLoaded {}

/// Registers the inline-code font once per app.
pub(crate) fn ensure_inline_mono(cx: &mut App) {
    if cx.has_global::<InlineMonoLoaded>() {
        return;
    }
    // A failed registration falls back to the system's font substitution: never fatal for a paragraph.
    cx.text_system().add_fonts(vec![Cow::Borrowed(INLINE_MONO_TTF)]).ok();
    cx.set_global(InlineMonoLoaded);
}
