//! CSS timing functions for the web keyframes this crate ports. GPUI's own `ease_in_out` is quadratic; CSS
//! `ease-in-out` and the `--hz-ease-*` tokens are cubic béziers.

/// CSS `cubic-bezier(x1, y1, x2, y2)`: maps a time fraction to progress (Newton steps on x, then bisection).
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 + Copy {
    let curve = |a: f32, b: f32, t: f32| {
        let u = 1. - t;
        3. * u * u * t * a + 3. * u * t * t * b + t * t * t
    };
    let slope = |a: f32, b: f32, t: f32| {
        let u = 1. - t;
        3. * u * u * a + 6. * u * t * (b - a) + 3. * t * t * (1. - b)
    };
    move |x: f32| {
        let x = x.clamp(0., 1.);
        let mut t = x;
        for _ in 0..8 {
            let dx = curve(x1, x2, t) - x;
            let d = slope(x1, x2, t);
            if dx.abs() < 1e-5 || d.abs() < 1e-6 {
                break;
            }
            t = (t - dx / d).clamp(0., 1.);
        }
        if (curve(x1, x2, t) - x).abs() > 1e-4 {
            let (mut lo, mut hi) = (0f32, 1f32);
            for _ in 0..24 {
                t = (lo + hi) / 2.;
                if curve(x1, x2, t) < x { lo = t } else { hi = t }
            }
        }
        curve(y1, y2, t)
    }
}

/// CSS `ease-in-out`.
pub fn ease_in_out(t: f32) -> f32 {
    cubic_bezier(0.42, 0., 0.58, 1.)(t)
}

/// `--hz-ease-out`: `cubic-bezier(0.23, 1, 0.32, 1)`.
pub fn hz_ease_out(t: f32) -> f32 {
    cubic_bezier(0.23, 1., 0.32, 1.)(t)
}

/// `--hz-ease-in-out`: `cubic-bezier(0.77, 0, 0.175, 1)`.
pub fn hz_ease_in_out(t: f32) -> f32 {
    cubic_bezier(0.77, 0., 0.175, 1.)(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_and_symmetry() {
        for f in [ease_in_out, hz_ease_out, hz_ease_in_out] {
            assert!(f(0.).abs() < 1e-3);
            assert!((f(1.) - 1.).abs() < 1e-3);
        }
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-3);
        assert!(hz_ease_out(0.2) > 0.6);
    }
}
