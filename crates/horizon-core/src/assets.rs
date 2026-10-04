//! [`Assets`]: the GPUI [`AssetSource`] serving HorizonUI's icons. Register it once when building the app:
//!
//! ```ignore
//! gpui_platform::application().with_assets(horizon::Assets)
//! ```
//!
//! GPUI's `svg().path(..)` loads through the app's asset source (gpui `svg_renderer.rs` `render_alpha_mask`) and
//! rasterizes once per path and pixel size into the sprite atlas, so an icon costs no allocation or parsing per frame.
//! (`svg().data(bytes)` would hash the bytes and format a cache key on every paint.)

use crate::components::icon::IconName;
use crate::components::spinner::SPINNER_SVG;
use crate::components::checkbox::{CHECK_SVG, MINUS_SVG};
use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

/// HorizonUI's own glyphs beside the icon set.
const GLYPHS: &[(&str, &[u8])] = &[
    (SPINNER_SVG, include_bytes!("components/spinner.svg")),
    (CHECK_SVG, include_bytes!("components/checkbox-check.svg")),
    (MINUS_SVG, include_bytes!("components/checkbox-minus.svg")),
];

/// The asset source HorizonUI components load from. Paths: `icons/<lucide-name>.svg`, `horizon/<glyph>.svg`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let icon = IconName::ALL.iter().find(|icon| icon.path() == path).map(|icon| icon.svg());
        let glyph = || GLYPHS.iter().find(|(p, _)| *p == path).map(|(_, bytes)| *bytes);
        Ok(icon.or_else(glyph).map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(IconName::ALL
            .iter()
            .map(|icon| icon.path())
            .chain(GLYPHS.iter().map(|(p, _)| *p))
            .filter(|p| p.starts_with(path))
            .map(SharedString::new_static)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_loads_with_horizon_stroke() {
        for icon in IconName::ALL {
            let bytes = Assets.load(icon.path()).unwrap().expect("icon asset");
            let svg = std::str::from_utf8(&bytes).unwrap();
            assert!(svg.contains(r#"stroke-width="1.6""#), "{icon:?} keeps lucide's stroke width");
        }
        assert!(Assets.load("icons/missing.svg").unwrap().is_none());
        assert_eq!(Assets.list("icons/").unwrap().len(), IconName::ALL.len());
    }
}
