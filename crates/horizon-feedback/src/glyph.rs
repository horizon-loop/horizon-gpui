//! Generated monochrome SVG glyphs (rings, arcs) painted straight from a canvas.
//!
//! Each glyph is described by a small [`Glyph`] value; its SVG markup and atlas path are built once per distinct value
//! (thread-local cache) and rasterized once per size by GPUI's sprite atlas (resvg, the same anti-aliasing as the
//! web's SVG). Painting is one monochrome sprite, optionally rotated about its centre on the GPU, so spinning a glyph
//! costs no rasterization and no allocation per frame.

use gpui::{App, Bounds, Hsla, Pixels, Radians, SharedString, TransformationMatrix, Window};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write;
use std::rc::Rc;

/// Hundredths of a px (or of a turn): a hashable quantized float.
fn q(value: f32) -> i32 {
    (value * 100.).round() as i32
}

/// One generated glyph on a `size` x `size` canvas (CSS px).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Glyph {
    /// A circle stroke of radius `r` centred in the box.
    Ring { size: i32, stroke: i32, r: i32 },
    /// Part of that ring: `len` of a turn, clockwise from `from` (0 = 12 o'clock), turns in hundredths of a percent
    /// (1/10000). `round` gives round caps (web `stroke-linecap="round"`).
    Arc { size: i32, stroke: i32, r: i32, from: i32, len: i32, round: bool },
}

impl Glyph {
    /// The ring of radius `(size - stroke) / 2`, touching the box.
    pub fn ring(size: f32, stroke: f32) -> Self {
        Glyph::Ring { size: q(size), stroke: q(stroke), r: q((size - stroke) / 2.) }
    }

    /// An arc of the ring of radius `(size - stroke) / 2`.
    pub fn arc(size: f32, stroke: f32, from: f32, len: f32, round: bool) -> Self {
        Self::arc_r(size, stroke, (size - stroke) / 2., from, len, round)
    }

    pub fn ring_r(size: f32, stroke: f32, r: f32) -> Self {
        Glyph::Ring { size: q(size), stroke: q(stroke), r: q(r) }
    }

    pub fn arc_r(size: f32, stroke: f32, r: f32, from: f32, len: f32, round: bool) -> Self {
        let turn = |t: f32| (t * 10_000.).round() as i32;
        Glyph::Arc { size: q(size), stroke: q(stroke), r: q(r), from: turn(from), len: turn(len), round }
    }

    fn markup(self) -> String {
        let mut out = String::with_capacity(256);
        let px = |v: i32| v as f32 / 100.;
        let (size, stroke, r) = match self {
            Glyph::Ring { size, stroke, r } | Glyph::Arc { size, stroke, r, .. } => (px(size), px(stroke), px(r)),
        };
        let _ = write!(
            out,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}" fill="none">"#
        );
        let c = size / 2.;
        match self {
            Glyph::Ring { .. } => {
                let _ = write!(out, r##"<circle cx="{c}" cy="{c}" r="{r}" stroke="#000" stroke-width="{stroke}"/>"##);
            }
            Glyph::Arc { from, len, round, .. } => {
                let from = from as f32 / 10_000.;
                let len = (len as f32 / 10_000.).clamp(0., 1.);
                let cap = if round { "round" } else { "butt" };
                if len >= 0.9999 {
                    let _ = write!(
                        out,
                        r##"<circle cx="{c}" cy="{c}" r="{r}" stroke="#000" stroke-width="{stroke}" stroke-linecap="{cap}"/>"##
                    );
                } else if len > 0. {
                    let at = |t: f32| {
                        let a = (t - 0.25) * std::f32::consts::TAU;
                        (c + r * a.cos(), c + r * a.sin())
                    };
                    let (x0, y0) = at(from);
                    let (x1, y1) = at(from + len);
                    let large = u8::from(len > 0.5);
                    let _ = write!(
                        out,
                        r##"<path d="M {x0:.3} {y0:.3} A {r} {r} 0 {large} 1 {x1:.3} {y1:.3}" stroke="#000" stroke-width="{stroke}" stroke-linecap="{cap}"/>"##
                    );
                }
            }
        }
        out.push_str("</svg>");
        out
    }
}

thread_local! {
    static CACHE: RefCell<HashMap<Glyph, (SharedString, Rc<[u8]>)>> = RefCell::new(HashMap::new());
}

/// Paints `glyph` into `bounds` in `color`, rotated by `rotation` about the centre.
pub(crate) fn paint(glyph: Glyph, bounds: Bounds<Pixels>, color: Hsla, rotation: f32, window: &mut Window, cx: &App) {
    let (path, data) = CACHE.with(|cache| {
        cache
            .borrow_mut()
            .entry(glyph)
            .or_insert_with(|| {
                let markup = glyph.markup();
                (SharedString::from(format!("hz-feedback/{glyph:?}")), Rc::from(markup.into_bytes()))
            })
            .clone()
    });
    let transformation = if rotation == 0. {
        TransformationMatrix::unit()
    } else {
        let center = bounds.center();
        let scale = window.scale_factor();
        TransformationMatrix::unit()
            .translate(center.scale(scale))
            .rotate(Radians(rotation))
            .translate(center.scale(-scale))
    };
    let _ = window.paint_svg(bounds, path, Some(&data), transformation, color, cx);
}
