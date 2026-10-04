//! Colour helpers for the gradients this crate samples by hand (CSS gradients interpolate in Oklab by default).

use gpui::Hsla;
use horizon_core::color::Oklch;

fn lab(c: Oklch) -> [f32; 4] {
    let h = c.h.to_radians();
    [c.l, c.c * h.cos(), c.c * h.sin(), c.a]
}

/// CSS gradient interpolation between two colours (Oklab, straight line).
pub(crate) fn oklab_mix(a: Oklch, b: Oklch, t: f32) -> Hsla {
    let (x, y) = (lab(a), lab(b));
    let m = |i: usize| x[i] + (y[i] - x[i]) * t;
    let (l, aa, bb, alpha) = (m(0), m(1), m(2), m(3));
    let h = bb.atan2(aa).to_degrees().rem_euclid(360.);
    Oklch { l, c: aa.hypot(bb), h, a: alpha }.to_hsla()
}

/// Samples a multi-stop gradient (`stops` sorted by position) at `t`.
pub(crate) fn sample(stops: &[(f32, Oklch)], t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    for pair in stops.windows(2) {
        let ((p0, c0), (p1, c1)) = (pair[0], pair[1]);
        if t <= p1 {
            let span = (p1 - p0).max(1e-6);
            return oklab_mix(c0, c1, ((t - p0) / span).clamp(0., 1.));
        }
    }
    stops.last().map_or(gpui::transparent_black(), |(_, c)| c.to_hsla())
}

/// Paints a rounded quad with a three-stop gradient `from → mid (at `split`) → to` at `angle` (CSS degrees), as GPUI
/// gradients carry two stops: the quad is painted twice, each clipped to its side of the split (the split line runs
/// through the centre along the gradient's minor axis, exact for the near-axis angles of small marks).
pub(crate) fn paint_three_stop(
    bounds: gpui::Bounds<gpui::Pixels>,
    radius: f32,
    angle: f32,
    (from, mid, to): (Hsla, Hsla, Hsla),
    split: f32,
    window: &mut gpui::Window,
) {
    use gpui::{Bounds, ContentMask, Corners, fill, linear_color_stop, linear_gradient, point, px, size};
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    if w <= 0. || h <= 0. {
        return;
    }
    // GPUI's gradient parameter (gpui-pre-apple `shaders.metal`, `fill_color` case 1).
    let r = (angle - 90.).to_radians();
    let (mut dx, mut dy) = (r.cos(), r.sin());
    if w > h {
        dy *= h / w
    } else {
        dx *= w / h
    }
    let len = dx.hypot(dy);
    let (x0, y0) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (first, second) = if dx.abs() > dy.abs() {
        let at = w / 2. + (split * w - w / 2.) * len / dx;
        let (left, right) = (
            Bounds::new(point(px(x0), px(y0)), size(px(at.clamp(0., w)), px(h))),
            Bounds::new(point(px(x0 + at.clamp(0., w)), px(y0)), size(px((w - at).clamp(0., w)), px(h))),
        );
        if dx > 0. { (left, right) } else { (right, left) }
    } else {
        let at = h / 2. + (split * h - h / 2.) * len / dy;
        let (top, bottom) = (
            Bounds::new(point(px(x0), px(y0)), size(px(w), px(at.clamp(0., h)))),
            Bounds::new(point(px(x0), px(y0 + at.clamp(0., h))), size(px(w), px((h - at).clamp(0., h)))),
        );
        if dy > 0. { (top, bottom) } else { (bottom, top) }
    };
    let oklab = gpui::ColorSpace::Oklab;
    let halves = [
        (first, linear_gradient(angle, linear_color_stop(from, 0.), linear_color_stop(mid, split)).color_space(oklab)),
        (second, linear_gradient(angle, linear_color_stop(mid, split), linear_color_stop(to, 1.)).color_space(oklab)),
    ];
    for (mask, background) in halves {
        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            window.paint_quad(fill(bounds, background).corner_radii(Corners::all(px(radius))));
        });
    }
}
