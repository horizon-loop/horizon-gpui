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

/// Registers the bundled faces with the app's text system and turns font smoothing off. [`crate::Theme::init`] calls
/// it.
pub fn register(cx: &App) -> gpui::Result<()> {
    #[cfg(target_os = "macos")]
    antialiased_text();
    cx.text_system().add_fonts(FACES.iter().map(|face| Cow::Borrowed(*face)).collect())
}

/// The web's `.hz-root { -webkit-font-smoothing: antialiased }`. With font smoothing on (the macOS default), GPUI
/// thickens glyph strokes the way CoreGraphics does, by the text colour's luminance: up to 4 levels for light text,
/// so dark-theme text came out visibly bolder than the design. GPUI reads `AppleFontSmoothing` from the app's
/// preferences once, at the first glyph; registering 0 in the registration domain (volatile, nothing is written to
/// disk, and a user's own `AppleFontSmoothing` setting still wins) gives plain grayscale antialiasing.
#[cfg(target_os = "macos")]
fn antialiased_text() {
    use objc2_foundation::{NSDictionary, NSNumber, NSUserDefaults, ns_string};
    let off = NSNumber::new_i32(0);
    let defaults = NSDictionary::from_slices(&[ns_string!("AppleFontSmoothing")], &[off.as_ref()]);
    // SAFETY: the dictionary maps an NSString key to a property-list value, as `registerDefaults:` requires.
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&defaults) };
}
