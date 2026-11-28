//! Padding audit: the measurable half of the padding rules (`skills/horizon-gpui/references/padding.md`).
//!
//! Tests lay a container out on GPUI's test platform, read the painted bounds of the container and its items
//! (`VisualTestContext::debug_bounds`; [`crate::components::Tray`] tags itself `hz-tray`, keys `hz-key:<id>`) and call
//! [`audit`] or [`assert_padding`]. Geometry only, no GPUI state: the same check runs on any bounds.
//!
//! What it checks, for a container holding one row (or one column) of items:
//!
//! - **Uniform** (P2): trays, wells and tracks pad every side the same.
//! - **Centred** (P5, P6): one-line content sits at equal top and bottom insets; centred controls (buttons, chips,
//!   keys) also at equal leading and trailing insets.
//! - **Boundary ≥ gap** (P4): the inset is at least the largest gap between neighbouring items.
//! - **Concentric** (P3): an item that sits in a corner region (inset smaller than the container's radius) has radius
//!   `outer − inset`, both clamped to half their box's shorter side, as GPUI paints them.

use gpui::{Bounds, Pixels};
use std::fmt;

/// Rendered-pixel tolerance: layout snaps to device pixels at 2x, so half a CSS pixel is the finest real difference.
pub const TOLERANCE: f32 = 0.5;

/// Distances from the container's edges to the union of its items, in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// What a container promises about its padding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaddingRule {
    /// All four insets equal (trays, wells, segmented tracks, toolbars).
    pub uniform: bool,
    /// Top inset = bottom inset.
    pub centred_y: bool,
    /// Leading inset = trailing inset.
    pub centred_x: bool,
    /// The inset is at least the largest gap between items.
    pub boundary_over_gap: bool,
    /// Items in a corner region follow the container's corner (inner radius = outer − inset).
    pub concentric: bool,
}

impl PaddingRule {
    /// Trays, toolbars, wells and segmented tracks: every rule.
    pub fn uniform() -> Self {
        PaddingRule { uniform: true, centred_y: true, centred_x: true, boundary_over_gap: true, concentric: true }
    }

    /// Buttons, chips, tags: content centred both ways.
    pub fn control() -> Self {
        PaddingRule { uniform: false, centred_y: true, centred_x: true, boundary_over_gap: true, concentric: false }
    }

    /// List rows and bars of leading content: centred vertically, start-aligned.
    pub fn row() -> Self {
        PaddingRule { uniform: false, centred_y: true, centred_x: false, boundary_over_gap: false, concentric: false }
    }
}

/// A box and its corner radius in px (a pill passes its half height, or any larger value: it is clamped).
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub bounds: Bounds<Pixels>,
    pub radius: f32,
}

impl Shape {
    pub fn new(bounds: Bounds<Pixels>, radius: f32) -> Self {
        Shape { bounds, radius }
    }

    /// The radius GPUI paints: at most half the shorter side (gpui `Corners::clamp_radii_for_quad_size`).
    fn painted_radius(&self) -> f32 {
        let size = self.bounds.size;
        self.radius.min(f32::from(size.width.min(size.height)) / 2.)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Violation {
    /// Insets that should match differ.
    Unbalanced { what: &'static str, a: f32, b: f32 },
    /// Insets differ between the axes of a uniform container.
    NotUniform { insets: Insets },
    /// The container's edge is closer to its items than they typically are to each other.
    TighterThanGap { inset: f32, gap: f32 },
    /// An item in a corner region does not follow the corner.
    NotConcentric { item: usize, outer: f32, inset: f32, expected: f32, actual: f32 },
    /// An item pokes out of the container.
    Overflow { insets: Insets },
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Violation::Unbalanced { what, a, b } => write!(f, "{what} differ: {a:.1}px vs {b:.1}px"),
            Violation::NotUniform { insets: i } => write!(
                f,
                "insets are not uniform: top {:.1}, right {:.1}, bottom {:.1}, left {:.1} (pad every side the same)",
                i.top, i.right, i.bottom, i.left
            ),
            Violation::TighterThanGap { inset, gap } => {
                write!(f, "edge inset {inset:.1}px is tighter than the {gap:.1}px typical gap between items")
            }
            Violation::NotConcentric { item, outer, inset, expected, actual } => write!(
                f,
                "item {item}: radius {actual:.1}px, expected {expected:.1}px (outer {outer:.1} − inset {inset:.1})"
            ),
            Violation::Overflow { insets: i } => write!(
                f,
                "items overflow the container: top {:.1}, right {:.1}, bottom {:.1}, left {:.1}",
                i.top, i.right, i.bottom, i.left
            ),
        }
    }
}

/// The insets of `items` inside `outer`.
pub fn insets(outer: Bounds<Pixels>, items: &[Bounds<Pixels>]) -> Option<Insets> {
    let first = items.first()?;
    let union = items.iter().skip(1).fold(*first, |acc, b| acc.union(b));
    Some(Insets {
        top: f32::from(union.top() - outer.top()),
        right: f32::from(outer.right() - union.right()),
        bottom: f32::from(outer.bottom() - union.bottom()),
        left: f32::from(union.left() - outer.left()),
    })
}

/// The typical (median) space between neighbouring items along the row (or column) they form. The median, not the
/// largest: separators and group breaks are deliberately wider than the gap inside a group.
fn typical_gap(items: &[Bounds<Pixels>]) -> f32 {
    let mut sorted: Vec<_> = items.to_vec();
    let row = items.windows(2).all(|w| f32::from((w[0].center().y - w[1].center().y).abs()) <= TOLERANCE);
    let mut gaps: Vec<f32> = if row {
        sorted.sort_by(|a, b| f32::from(a.left()).total_cmp(&f32::from(b.left())));
        sorted.windows(2).map(|w| f32::from(w[1].left() - w[0].right())).collect()
    } else {
        sorted.sort_by(|a, b| f32::from(a.top()).total_cmp(&f32::from(b.top())));
        sorted.windows(2).map(|w| f32::from(w[1].top() - w[0].bottom())).collect()
    };
    gaps.sort_by(f32::total_cmp);
    gaps.get(gaps.len() / 2).copied().unwrap_or(0.)
}

/// Every violation of `rule` by `items` inside `outer`.
pub fn audit(outer: Shape, items: &[Shape], rule: PaddingRule) -> Vec<Violation> {
    let bounds: Vec<_> = items.iter().map(|s| s.bounds).collect();
    let Some(i) = insets(outer.bounds, &bounds) else { return Vec::new() };
    let mut out = Vec::new();
    if [i.top, i.right, i.bottom, i.left].iter().any(|v| *v < -TOLERANCE) {
        out.push(Violation::Overflow { insets: i });
        return out;
    }
    let differ = |a: f32, b: f32| (a - b).abs() > TOLERANCE;
    if rule.uniform && (differ(i.top, i.bottom) || differ(i.left, i.right) || differ(i.top, i.left)) {
        out.push(Violation::NotUniform { insets: i });
    } else {
        if rule.centred_y && differ(i.top, i.bottom) {
            out.push(Violation::Unbalanced { what: "top and bottom insets", a: i.top, b: i.bottom });
        }
        if rule.centred_x && differ(i.left, i.right) {
            out.push(Violation::Unbalanced { what: "leading and trailing insets", a: i.left, b: i.right });
        }
    }
    if rule.boundary_over_gap {
        let gap = typical_gap(&bounds);
        let inset = i.top.min(i.right).min(i.bottom).min(i.left);
        if gap - inset > TOLERANCE {
            out.push(Violation::TighterThanGap { inset, gap });
        }
    }
    if rule.concentric {
        let outer_r = outer.painted_radius();
        for (ix, item) in items.iter().enumerate() {
            // Only items that reach into a corner region: within the radius of two adjacent edges.
            let left = f32::from(item.bounds.left() - outer.bounds.left());
            let right = f32::from(outer.bounds.right() - item.bounds.right());
            let top = f32::from(item.bounds.top() - outer.bounds.top());
            let bottom = f32::from(outer.bounds.bottom() - item.bounds.bottom());
            let horizontal = left.min(right);
            let vertical = top.min(bottom);
            if horizontal >= outer_r || vertical >= outer_r {
                continue;
            }
            let inset = horizontal.max(vertical);
            let expected = (outer_r - inset).max(0.).min(f32::from(item.bounds.size.width.min(item.bounds.size.height)) / 2.);
            let actual = item.painted_radius();
            if (expected - actual).abs() > TOLERANCE {
                out.push(Violation::NotConcentric { item: ix, outer: outer_r, inset, expected, actual });
            }
        }
    }
    out
}

/// [`audit`], panicking with every violation and the container's name.
#[track_caller]
pub fn assert_padding(name: &str, outer: Shape, items: &[Shape], rule: PaddingRule) {
    let violations = audit(outer, items, rule);
    if !violations.is_empty() {
        let lines: Vec<String> = violations.iter().map(|v| format!("  - {v}")).collect();
        panic!("padding rules broken in `{name}` (skills/horizon-gpui/references/padding.md):\n{}", lines.join("\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn a_pill_toolbar_passes() {
        // Tray 56 tall, padding 8, round keys of 40 with 4px gaps: uniform, 8 ≥ 4, keys r20 = 28 − 8.
        let outer = Shape::new(rect(0., 0., 8. + 40. * 3. + 4. * 2. + 8., 56.), 1000.);
        let keys: Vec<_> = (0..3).map(|i| Shape::new(rect(8. + i as f32 * 44., 8., 40., 40.), 20.)).collect();
        assert_eq!(audit(outer, &keys, PaddingRule::uniform()), Vec::new());
    }

    #[test]
    fn square_keys_in_a_pill_tray_are_not_concentric() {
        let outer = Shape::new(rect(0., 0., 100., 56.), 1000.);
        let keys = [Shape::new(rect(8., 8., 40., 40.), 12.), Shape::new(rect(52., 8., 40., 40.), 12.)];
        let violations = audit(outer, &keys, PaddingRule::uniform());
        assert!(matches!(violations[..], [Violation::NotConcentric { item: 0, .. }, Violation::NotConcentric { item: 1, .. }]));
    }

    #[test]
    fn uneven_padding_and_a_tight_edge_are_reported() {
        // px 12 / py 4 with a 10px gap: not uniform, and the 4px edge is tighter than the gap.
        let outer = Shape::new(rect(0., 0., 12. + 30. + 10. + 30. + 12., 38.), 8.);
        let items = [Shape::new(rect(12., 4., 30., 30.), 4.), Shape::new(rect(52., 4., 30., 30.), 4.)];
        let violations = audit(outer, &items, PaddingRule::uniform());
        assert!(violations.iter().any(|v| matches!(v, Violation::NotUniform { .. })));
        assert!(violations.iter().any(|v| matches!(v, Violation::TighterThanGap { .. })));
    }

    #[test]
    fn off_centre_rows_are_reported_and_start_aligned_text_is_not() {
        let outer = Shape::new(rect(0., 0., 200., 32.), 8.);
        let label = [Shape::new(rect(10., 6., 120., 18.), 0.)];
        let violations = audit(outer, &label, PaddingRule::row());
        assert_eq!(violations, [Violation::Unbalanced { what: "top and bottom insets", a: 6., b: 8. }]);
    }
}
