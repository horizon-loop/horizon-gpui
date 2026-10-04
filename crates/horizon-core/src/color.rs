//! OKLCH parsing and arithmetic (port of `horizon-ui-gpuix/src/theme/color.ts`) plus conversion to GPUI colours.
//!
//! Tokens are OKLCH strings. Mixes and alpha scaling run in OKLCH, as CSS `color-mix(in oklch, ..)` does, and the
//! result converts to sRGB once at theme load: GPUI paints `Hsla`, so nothing here runs per frame.

use gpui::{Hsla, Rgba};
use std::fmt;

/// An OKLCH colour: lightness 0..1, chroma, hue in degrees, alpha 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
    pub a: f32,
}

pub const WHITE: Oklch = Oklch { l: 1., c: 0., h: 0., a: 1. };
pub const BLACK: Oklch = Oklch { l: 0., c: 0., h: 0., a: 1. };

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "expected an oklch() colour like `oklch(62% 0.19 254 / 0.5)`, got `{}`", self.0)
    }
}

impl std::error::Error for ParseError {}

/// Parses `oklch(L% C H)` or `oklch(L% C H / A)`, the only form the token files use.
pub fn parse(color: &str) -> Result<Oklch, ParseError> {
    let err = || ParseError(color.to_owned());
    let body = color.trim().strip_prefix("oklch(").and_then(|s| s.strip_suffix(')')).ok_or_else(err)?;
    let (lch, alpha) = match body.split_once('/') {
        Some((lch, alpha)) => (lch, Some(alpha.trim())),
        None => (body, None),
    };
    let mut parts = lch.split_whitespace();
    let l = parts.next().and_then(|s| s.strip_suffix('%')).and_then(|s| s.parse::<f32>().ok()).ok_or_else(err)?;
    let c = parts.next().and_then(|s| s.parse::<f32>().ok()).ok_or_else(err)?;
    let h = parts.next().and_then(|s| s.parse::<f32>().ok()).ok_or_else(err)?;
    if parts.next().is_some() {
        return Err(err());
    }
    let a = match alpha {
        Some(a) => a.parse::<f32>().map_err(|_| err())?,
        None => 1.,
    };
    Ok(Oklch { l: l / 100., c, h, a })
}

impl fmt::Display for Oklch {
    /// Formats like the TS `format()`: rounded, alpha omitted when opaque.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let round = |n: f32, digits: i32| {
            let p = 10f32.powi(digits);
            (n * p).round() / p
        };
        write!(f, "oklch({}% {} {}", round(self.l * 100., 2), round(self.c, 4), round(self.h, 2))?;
        if self.a < 1. {
            write!(f, " / {}", round(self.a, 4))?;
        }
        write!(f, ")")
    }
}

/// `color-mix(in oklch, a, b <amount>)`: `amount` is b's share (0..1). An achromatic side takes the other's hue, as
/// CSS treats its hue as missing; hue interpolates along the shorter arc.
pub fn mix(a: Oklch, b: Oklch, amount: f32) -> Oklch {
    let t = amount.clamp(0., 1.);
    let h = if a.c < 1e-4 {
        b.h
    } else if b.c < 1e-4 {
        a.h
    } else {
        a.h + t * ((((b.h - a.h) % 360.) + 540.) % 360. - 180.)
    };
    Oklch {
        l: a.l + (b.l - a.l) * t,
        c: a.c + (b.c - a.c) * t,
        h: (h + 360.) % 360.,
        a: a.a + (b.a - a.a) * t,
    }
}

/// The same colour with its alpha multiplied by `a` (`color-mix(in oklch, c <a>, transparent)`).
pub fn alpha(color: Oklch, a: f32) -> Oklch {
    Oklch { a: color.a * a, ..color }
}

impl Oklch {
    /// Gamma-encoded sRGB, each channel clipped to 0..1 (out-of-gamut tokens clip, as Chrome renders them).
    pub fn to_rgba(self) -> Rgba {
        let (sin, cos) = self.h.to_radians().sin_cos();
        let (a, b) = (self.c * cos, self.c * sin);
        let l_ = self.l + 0.396_337_78 * a + 0.215_803_76 * b;
        let m_ = self.l - 0.105_561_346 * a - 0.063_854_17 * b;
        let s_ = self.l - 0.089_484_18 * a - 1.291_485_5 * b;
        let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
        let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
        let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
        let bl = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
        let encode = |x: f32| {
            let x = x.clamp(0., 1.);
            if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1. / 2.4) - 0.055 }
        };
        Rgba { r: encode(r), g: encode(g), b: encode(bl), a: self.a.clamp(0., 1.) }
    }

    pub fn to_hsla(self) -> Hsla {
        self.to_rgba().into()
    }
}

impl From<Oklch> for Hsla {
    fn from(color: Oklch) -> Self {
        color.to_hsla()
    }
}

/// `top` composited over an opaque `bottom` (source-over in gamma-encoded sRGB, as browsers and GPUI blend).
pub fn over(top: Rgba, bottom: Rgba) -> Rgba {
    let mix = |t: f32, b: f32| t * top.a + b * (1. - top.a);
    Rgba { r: mix(top.r, bottom.r), g: mix(top.g, bottom.g), b: mix(top.b, bottom.b), a: 1. }
}

/// WCAG 2 contrast ratio (1..21) between two opaque colours.
pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let luminance = |c: Rgba| {
        let lin = |x: f32| if x <= 0.040_45 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    };
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_like_the_ts_port() {
        let c = parse("oklch(62% 0.19 254 / 0.5)").unwrap();
        assert_eq!(c, Oklch { l: 0.62, c: 0.19, h: 254., a: 0.5 });
        assert_eq!(parse("oklch(100% 0 0)").unwrap(), WHITE);
        assert!(parse("#fff").is_err());
        assert_eq!(mix(parse("oklch(20% 0 0)").unwrap(), WHITE, 0.5).to_string(), "oklch(60% 0 0)");
        assert_eq!(alpha(BLACK, 0.5).to_string(), "oklch(0% 0 0 / 0.5)");
    }

    #[test]
    fn converts_to_srgb() {
        let white = WHITE.to_rgba();
        assert!((white.r - 1.).abs() < 1e-3 && (white.g - 1.).abs() < 1e-3 && (white.b - 1.).abs() < 1e-3);
        let black = BLACK.to_rgba();
        assert!(black.r.abs() < 1e-6 && black.g.abs() < 1e-6 && black.b.abs() < 1e-6);
        // oklch(62.8% 0.2577 29.23) is CSS `red`.
        let red = parse("oklch(62.8% 0.2577 29.23)").unwrap().to_rgba();
        assert!((red.r - 1.).abs() < 0.01 && red.g < 0.02 && red.b < 0.02, "{red:?}");
    }
}
