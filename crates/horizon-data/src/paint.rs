//! Paint helpers shared by the data components: name → initials and categorical colour (web `data/cat.ts`), the AI
//! gradient fill (`bg-hz-ai`), the `shadow-hz-btn` stack and the `--hz-ease-out` curve.

use gpui::{BoxShadow, Div, Hsla, Styled, div, linear_color_stop, linear_gradient, point, px};
use horizon_core::components::CatColor;
use horizon_core::{Theme, ThemeName};

/// Initials from the first and last word, splitting on anything that is not a letter or digit
/// (`"payments-service"` → `"PS"`; one word gives its first two letters). Web `initials`.
pub fn initials(name: &str) -> String {
    let mut words = name.split(|ch: char| !ch.is_alphanumeric()).filter(|w| !w.is_empty());
    let Some(first) = words.next() else { return String::new() };
    let letters: String = match words.next_back() {
        Some(last) => first.chars().take(1).chain(last.chars().take(1)).collect(),
        None => first.chars().take(2).collect(),
    };
    letters.to_uppercase()
}

/// The categorical colour a name hashes to (web Avatar `hash`: `h = h * 31 + codepoint`, u32 wrapping, mod 8).
pub fn cat_for_name(name: &str) -> CatColor {
    let hash = name.chars().fold(0u32, |h, ch| h.wrapping_mul(31).wrapping_add(ch as u32));
    CatColor::ALL[(hash % CatColor::ALL.len() as u32) as usize]
}

/// Web `bg-hz-ai`: `linear-gradient(110deg, ai-1, ai-2 55%, ai-3)` as two layers over a **square** parent (avatars,
/// dots; each layer `absolute inset-0`, round it like the parent). GPUI gradients carry two stops, so the lower layer
/// runs ai-2 → ai-3 from the 55% point (GPUI clamps below the first stop, so it holds ai-2 before it) and the upper one
/// fades ai-1 to transparent ai-1 by 55%: composited, `ai-1 * (1 - t) + ai-2 * t`, the sRGB interpolation CSS uses.
///
/// Gradient line: CSS spans `w |sin a| + h |cos a|` (1.28 w on a square at 110°) so the corners reach the end
/// colours; GPUI spans the box width along the angle (gpui-pre-apple `shaders.metal` `fill_color`). The stops are
/// remapped to GPUI's shorter line: `t_gpui = (t_css - (1 - k) / 2) / k`, `k = w / L_css`.
pub fn ai_fill(theme: &Theme) -> [Div; 2] {
    let c = &theme.color;
    let angle = 110f32.to_radians();
    let k = 1. / (angle.sin().abs() + angle.cos().abs());
    let at = |t: f32| (t - (1. - k) / 2.) / k;
    let lower = linear_gradient(110., linear_color_stop(c.ai_2, at(0.55)), linear_color_stop(c.ai_3, at(1.)));
    let upper =
        linear_gradient(110., linear_color_stop(c.ai_1, at(0.)), linear_color_stop(c.ai_1.opacity(0.), at(0.55)));
    [div().absolute().inset_0().bg(lower), div().absolute().inset_0().bg(upper)]
}

/// Web `--hz-shadow-btn`: light `0 0 0 1px ink/8%, 0 1px 2px ink/5%`; dark `0 0 0 1px white/8%, inset 0 1px 0
/// white/4%` (ink = `oklch(23% 0.01 264)`).
pub fn btn_shadow(theme: &Theme) -> Vec<BoxShadow> {
    let shadow = |color: Hsla, y: f32, blur: f32, spread: f32, inset: bool| BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset,
    };
    let ink = |a: f32| -> Hsla { horizon_core::color::Oklch { l: 0.23, c: 0.01, h: 264., a }.into() };
    let white = |a: f32| -> Hsla { horizon_core::color::Oklch { l: 1., c: 0., h: 0., a }.into() };
    match theme.name {
        ThemeName::Dark => vec![shadow(white(0.08), 0., 0., 1., false), shadow(white(0.04), 1., 0., 0., true)],
        _ => vec![shadow(ink(0.05), 1., 2., 0., false), shadow(ink(0.08), 0., 0., 1., false)],
    }
}

/// Web `--hz-ease-out`: `cubic-bezier(0.23, 1, 0.32, 1)`.
pub fn ease_out(t: f32) -> f32 {
    cubic_bezier(0.23, 1., 0.32, 1., t)
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` at progress `t` (Newton on x, bisection fallback).
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    let bez = |a: f32, b: f32, s: f32| {
        let u = 1. - s;
        3. * u * u * s * a + 3. * u * s * s * b + s * s * s
    };
    let d_bez = |a: f32, b: f32, s: f32| {
        let u = 1. - s;
        3. * u * u * a + 6. * u * s * (b - a) + 3. * s * s * (1. - b)
    };
    let mut s = t;
    for _ in 0..8 {
        let err = bez(x1, x2, s) - t;
        if err.abs() < 1e-5 {
            return bez(y1, y2, s);
        }
        let d = d_bez(x1, x2, s);
        if d.abs() < 1e-6 {
            break;
        }
        s = (s - err / d).clamp(0., 1.);
    }
    let (mut lo, mut hi) = (0f32, 1f32);
    s = t;
    for _ in 0..30 {
        let x = bez(x1, x2, s);
        if (x - t).abs() < 1e-5 {
            break;
        }
        if x < t { lo = s } else { hi = s }
        s = (lo + hi) / 2.;
    }
    bez(y1, y2, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_follow_the_web() {
        assert_eq!(initials("payments-service"), "PS");
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("Edsger W. Dijkstra"), "ED");
        assert_eq!(initials("apollo"), "AP");
        assert_eq!(initials(""), "");
    }

    #[test]
    fn ease_out_is_monotone_and_ends_at_one() {
        assert!(ease_out(0.).abs() < 1e-4);
        assert!((ease_out(1.) - 1.).abs() < 1e-4);
        assert!(ease_out(0.2) > 0.6, "front-loaded");
        let mut prev = 0.;
        for i in 0..=100 {
            let v = ease_out(i as f32 / 100.);
            assert!(v >= prev - 1e-4);
            prev = v;
        }
    }
}
