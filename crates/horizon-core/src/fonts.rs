//! Bundled static faces of the theme fonts (SIL OFL 1.1; licenses next to the files in `fonts/`).
//!
//! The variable Inter that users install (`Inter-VariableFont_opsz,wght.ttf`) makes CoreText query `fontd` over XPC
//! every time a line is shaped (`CTLineCreateWithAttributedString` -> `XTCopyPropertiesForFont`); in a scrolled list,
//! where lines re-enter the viewport and are shaped again, that was ~30% of draw time (spike `long`: scroll p99
//! 12-14 ms with the installed variable Inter, 4.9-5.8 ms with these static faces). Only the weights the components
//! use are bundled: Inter 400-700 upright, 400-600 italic (markdown emphasis, bold = semibold), JetBrains Mono 400/500
//! and 400 italic (code comments, editor ghost suggestions).

use gpui::App;
use std::borrow::Cow;

const FACES: [&[u8]; 10] = [
    include_bytes!("fonts/Inter-Regular.ttf"),
    include_bytes!("fonts/Inter-Medium.ttf"),
    include_bytes!("fonts/Inter-SemiBold.ttf"),
    include_bytes!("fonts/Inter-Bold.ttf"),
    include_bytes!("fonts/Inter-Italic.ttf"),
    include_bytes!("fonts/Inter-MediumItalic.ttf"),
    include_bytes!("fonts/Inter-SemiBoldItalic.ttf"),
    include_bytes!("fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("fonts/JetBrainsMono-Medium.ttf"),
    include_bytes!("fonts/JetBrainsMono-Italic.ttf"),
];

/// Registers the bundled faces with the app's text system. [`crate::Theme::init`] calls it.
pub fn register(cx: &App) -> gpui::Result<()> {
    cx.text_system().add_fonts(FACES.iter().map(|face| Cow::Borrowed(*face)).collect())
}
