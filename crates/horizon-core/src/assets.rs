//! [`Assets`]: the GPUI [`AssetSource`] serving HorizonUI's icons. Register it once when building the app:
//!
//! ```ignore
//! gpui_platform::application().with_assets(horizon::Assets)
//! ```
//!
//! GPUI's `svg().path(..)` loads through the app's asset source (gpui `svg_renderer.rs` `render_alpha_mask`) and
//! rasterizes once per path and pixel size into the sprite atlas, so an icon costs no allocation or parsing per frame.
//! (`svg().data(bytes)` would hash the bytes and format a cache key on every paint.)

use crate::components::icon::{DEFAULT_STROKE, IconName};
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

/// The asset source HorizonUI components load from. Paths: `icons/<lucide-name>.svg`,
/// `icons/<lucide-name>[@<stroke>][@fill].svg` (the same glyph at another stroke width and/or filled, see
/// [`IconName::variant_path`]), `horizon/<glyph>.svg`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Assets;

/// `icons/<name>[@<stroke>][@fill].svg`: the icon's SVG with its `stroke-width` rewritten and/or `fill="none"`
/// turned into a black fill (GPUI tints an svg's alpha mask, so any opaque colour reads as the tint).
fn icon_variant(path: &str) -> Option<Vec<u8>> {
    let rest = path.strip_suffix(".svg")?;
    let (rest, filled) = match rest.strip_suffix("@fill") {
        Some(rest) => (rest, true),
        None => (rest, false),
    };
    let (base, stroke) = match rest.rsplit_once('@') {
        Some((base, stroke)) => (base, Some(stroke.parse::<f32>().ok().filter(|stroke| *stroke > 0.)?)),
        None if filled => (rest, None),
        None => return None,
    };
    let icon = IconName::ALL.iter().find(|icon| icon.path().strip_suffix(".svg") == Some(base))?;
    let mut svg = std::str::from_utf8(icon.svg()).ok()?.to_owned();
    if let Some(stroke) = stroke {
        svg = svg.replace(&format!(r#"stroke-width="{DEFAULT_STROKE}""#), &format!(r#"stroke-width="{stroke}""#));
    }
    if filled {
        svg = svg.replace(r#"fill="none""#, r##"fill="#000""##);
    }
    Some(svg.into_bytes())
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let icon = IconName::ALL.iter().find(|icon| icon.path() == path).map(|icon| Cow::Borrowed(icon.svg()));
        let glyph = || GLYPHS.iter().find(|(p, _)| *p == path).map(|(_, bytes)| Cow::Borrowed(*bytes));
        Ok(icon.or_else(glyph).or_else(|| icon_variant(path).map(Cow::Owned)))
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
        let bytes = Assets.load(&IconName::Check.variant_path(2.4, false)).unwrap().expect("stroked icon asset");
        let svg = std::str::from_utf8(&bytes).unwrap();
        assert!(svg.contains(r#"stroke-width="2.4""#) && !svg.contains(r#"stroke-width="1.6""#));
        assert_eq!(IconName::Check.variant_path(2.4, false), "icons/check@2.4.svg");
        assert_eq!(IconName::Check.variant_path(DEFAULT_STROKE, false), IconName::Check.path());
        assert!(Assets.load("icons/check@0.svg").unwrap().is_none());
        assert_eq!(IconName::Pin.variant_path(DEFAULT_STROKE, true), "icons/pin@fill.svg");
        let bytes = Assets.load(&IconName::Pin.variant_path(DEFAULT_STROKE, true)).unwrap().expect("filled icon asset");
        let svg = std::str::from_utf8(&bytes).unwrap();
        assert!(svg.contains(r##"fill="#000""##) && svg.contains(r#"stroke-width="1.6""#) && !svg.contains(r#"fill="none""#));
        let bytes = Assets.load(&IconName::Pin.variant_path(2., true)).unwrap().expect("stroked filled icon asset");
        assert!(std::str::from_utf8(&bytes).unwrap().contains(r#"stroke-width="2""#));
        assert_eq!(Assets.list("icons/").unwrap().len(), IconName::ALL.len());
    }
}
