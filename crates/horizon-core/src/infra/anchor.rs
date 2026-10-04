//! Anchors and anchored placement: where a floating panel goes.
//!
//! ```text
//!   Anchor        shared cell holding the trigger's window bounds, written while the trigger prepaints
//!   track(..)     wraps the trigger element; takes no layout of its own (it reuses the child's layout node)
//!   Anchored      deferred-layer element: measures its child, picks a side (flipping when it does not fit),
//!                 aligns, applies the offsets, clamps into the window and blocks the mouse over the panel
//! ```
//!
//! Why not gpui-base's `Positioner`: it takes the trigger bounds when the element is built, so a panel built by the
//! overlay host (which renders before the page prepaints) trails a scrolling trigger by one frame, and it has no
//! `align_offset` (the web submenus use `alignOffset={-8}` so their first row lines up with the parent row).
//! `Anchored` reads the anchor cell during its own prepaint, which runs after the page's (deferred draws prepaint
//! last), so the panel moves in the same frame as its trigger. The side and clamp rules are gpui-base's
//! (`positioner.rs` `resolve_placement` / `clamp`), so placement behaves the same.

use gpui::{
    AnyElement, App, Bounds, Display, Element, ElementId, GlobalElementId, HitboxBehavior, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, Point, Position, Size, Style, Window, point, px,
};
use std::cell::Cell;
use std::rc::Rc;

/// Which side of the anchor a panel sits on (web `side`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Side {
    Top,
    Right,
    #[default]
    Bottom,
    Left,
}

impl Side {
    pub fn opposite(self) -> Self {
        match self {
            Side::Top => Side::Bottom,
            Side::Bottom => Side::Top,
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }

    fn is_vertical(self) -> bool {
        matches!(self, Side::Top | Side::Bottom)
    }
}

/// Alignment along the anchor edge (web `align`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

/// The trigger's window bounds, shared between the trigger (which writes them while it prepaints) and the panels
/// anchored to it. Cloning shares the cell.
#[derive(Clone, Default)]
pub struct Anchor(Rc<Cell<Option<Bounds<Pixels>>>>);

impl Anchor {
    pub fn new() -> Self {
        Self::default()
    }

    /// A per-element anchor kept in GPUI element state under `id` (stable across frames while rendered).
    pub fn keyed(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Self {
        window.use_keyed_state(id, cx, |_, _| Anchor::new()).read(cx).clone()
    }

    /// The bounds from the trigger's last prepaint; `None` before it has painted once.
    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.0.get()
    }

    pub fn set_bounds(&self, bounds: Bounds<Pixels>) {
        self.0.set(Some(bounds));
    }

    /// Whether `position` lies inside the anchor's last bounds.
    pub fn contains(&self, position: Point<Pixels>) -> bool {
        self.bounds().is_some_and(|bounds| bounds.contains(&position))
    }

    /// Wraps `element` so its bounds are recorded here every time it prepaints. Adds no layout node.
    pub fn track(&self, element: impl IntoElement) -> Tracked {
        Tracked { anchor: self.clone(), child: element.into_any_element() }
    }

    pub fn same(&self, other: &Anchor) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// See [`Anchor::track`].
pub struct Tracked {
    anchor: Anchor,
    child: AnyElement,
}

impl IntoElement for Tracked {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Tracked {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        // The child's node is this element's node: the wrapper is invisible to layout.
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.anchor.set_bounds(bounds);
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// What a panel is placed against.
#[derive(Clone)]
pub enum AnchorTarget {
    /// Beside an element's bounds.
    Element(Anchor),
    /// At a window point (context menus): treated as a zero-size anchor.
    Point(Point<Pixels>),
}

impl AnchorTarget {
    fn bounds(&self) -> Option<Bounds<Pixels>> {
        match self {
            AnchorTarget::Element(anchor) => anchor.bounds(),
            AnchorTarget::Point(point) => Some(Bounds::new(*point, Size::default())),
        }
    }
}

impl From<Anchor> for AnchorTarget {
    fn from(anchor: Anchor) -> Self {
        AnchorTarget::Element(anchor)
    }
}

impl From<Point<Pixels>> for AnchorTarget {
    fn from(point: Point<Pixels>) -> Self {
        AnchorTarget::Point(point)
    }
}

/// Placement options of an anchored panel (web Radix `side`, `align`, `sideOffset`, `alignOffset`,
/// `collisionPadding`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub side: Side,
    pub align: Align,
    /// Gap between anchor and panel.
    pub offset: f32,
    /// Shift along the anchor edge: +x for top/bottom, +y for left/right.
    pub align_offset: f32,
    /// Distance kept from the window edges.
    pub margin: f32,
}

impl Default for Placement {
    fn default() -> Self {
        Placement { side: Side::Bottom, align: Align::Start, offset: 6., align_offset: 0., margin: 8. }
    }
}

/// The panel's window bounds and the side it ended up on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resolved {
    pub bounds: Bounds<Pixels>,
    pub side: Side,
}

/// Places a panel of `size` against `anchor` in a `viewport`: the preferred side when it fits, else the opposite side
/// when that fits, else the roomier one; then clamped into the viewport `margin` px from each edge.
pub fn resolve(anchor: Bounds<Pixels>, size: Size<Pixels>, viewport: Size<Pixels>, placement: Placement) -> Resolved {
    let margin = px(placement.margin);
    let room = |side: Side| match side {
        Side::Top => anchor.top() - margin,
        Side::Bottom => viewport.height - margin - anchor.bottom(),
        Side::Left => anchor.left() - margin,
        Side::Right => viewport.width - margin - anchor.right(),
    };
    let need = |side: Side| if side.is_vertical() { size.height } else { size.width } + px(placement.offset);
    let preferred = placement.side;
    let side = if need(preferred) <= room(preferred) {
        preferred
    } else if need(preferred.opposite()) <= room(preferred.opposite()) {
        preferred.opposite()
    } else if room(preferred) >= room(preferred.opposite()) {
        preferred
    } else {
        preferred.opposite()
    };

    let shift = px(placement.align_offset);
    let along = |start: Pixels, len: Pixels, span: Pixels| match placement.align {
        Align::Start => start + shift,
        Align::Center => start + (len - span) / 2. + shift,
        Align::End => start + len - span - shift,
    };
    let offset = px(placement.offset);
    let origin = match side {
        Side::Top => point(along(anchor.left(), anchor.size.width, size.width), anchor.top() - offset - size.height),
        Side::Bottom => point(along(anchor.left(), anchor.size.width, size.width), anchor.bottom() + offset),
        Side::Left => point(anchor.left() - offset - size.width, along(anchor.top(), anchor.size.height, size.height)),
        Side::Right => point(anchor.right() + offset, along(anchor.top(), anchor.size.height, size.height)),
    };

    let mut bounds = Bounds::new(origin, size);
    let right_limit = (viewport.width - margin).max(margin);
    let bottom_limit = (viewport.height - margin).max(margin);
    if bounds.right() > right_limit {
        bounds.origin.x -= bounds.right() - right_limit;
    }
    if bounds.left() < margin {
        bounds.origin.x = margin;
    }
    if bounds.bottom() > bottom_limit {
        bounds.origin.y -= bounds.bottom() - bottom_limit;
    }
    if bounds.top() < margin {
        bounds.origin.y = margin;
    }
    Resolved { bounds, side }
}

/// A deferred-layer element that positions its children against an [`AnchorTarget`] (see the module docs).
/// Put it inside `deferred(..)`.
pub struct Anchored {
    target: AnchorTarget,
    placement: Placement,
    occlude: bool,
    resolved: Option<Rc<Cell<Option<Resolved>>>>,
    children: Vec<AnyElement>,
}

impl Anchored {
    pub fn new(target: impl Into<AnchorTarget>, placement: Placement) -> Self {
        Anchored { target: target.into(), placement, occlude: true, resolved: None, children: Vec::new() }
    }

    /// Lets the pointer through (tooltips): by default the panel blocks the mouse over its bounds, so what it covers
    /// stops reacting to a pointer that is over the panel.
    pub fn pass_through(mut self) -> Self {
        self.occlude = false;
        self
    }

    /// Receives the resolved bounds every prepaint (outside-press tests, arrows).
    pub fn report(mut self, cell: Rc<Cell<Option<Resolved>>>) -> Self {
        self.resolved = Some(cell);
        self
    }
}

impl ParentElement for Anchored {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl IntoElement for Anchored {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Anchored {
    type RequestLayoutState = Vec<LayoutId>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Vec<LayoutId>) {
        let children: Vec<LayoutId> = self.children.iter_mut().map(|child| child.request_layout(window, cx)).collect();
        let style = Style { position: Position::Absolute, display: Display::Flex, ..Style::default() };
        (window.request_layout(style, children.iter().copied(), cx), children)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        children: &mut Vec<LayoutId>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(anchor) = self.target.bounds() else {
            if let Some(cell) = &self.resolved {
                cell.set(None);
            }
            return;
        };
        let mut min = point(Pixels::MAX, Pixels::MAX);
        let mut max = Point::default();
        for id in children.iter() {
            let child = window.layout_bounds(*id);
            min = min.min(&child.origin);
            max = max.max(&child.bottom_right());
        }
        if children.is_empty() {
            min = Point::default();
        }
        let size: Size<Pixels> = (max - min).into();
        let resolved = resolve(anchor, size, window.viewport_size(), self.placement);
        if let Some(cell) = &self.resolved {
            cell.set(Some(resolved));
        }
        if self.occlude {
            window.insert_hitbox(resolved.bounds, HitboxBehavior::BlockMouse);
        }
        let offset = resolved.bounds.origin - bounds.origin;
        window.with_element_offset(point(offset.x.round(), offset.y.round()), |window| {
            for child in &mut self.children {
                child.prepaint(window, cx);
            }
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Vec<LayoutId>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.target.bounds().is_none() {
            return;
        }
        for child in &mut self.children {
            child.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn b(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    const VIEW: Size<Pixels> = Size { width: px(800.), height: px(600.) };

    #[test]
    fn prefers_side_then_flips_then_clamps() {
        let trigger = b(100., 100., 80., 30.);
        let panel = size(px(200.), px(100.));
        let below = resolve(trigger, panel, VIEW, Placement::default());
        assert_eq!(below.side, Side::Bottom);
        assert_eq!(below.bounds.origin, point(px(100.), px(136.)));

        // No room below: flips above.
        let low = b(100., 540., 80., 30.);
        let flipped = resolve(low, panel, VIEW, Placement::default());
        assert_eq!(flipped.side, Side::Top);
        assert_eq!(flipped.bounds.origin.y, px(540. - 6. - 100.));

        // Too wide for the right edge: shifted back inside the margin.
        let right = b(700., 100., 80., 30.);
        let clamped = resolve(right, panel, VIEW, Placement::default());
        assert_eq!(clamped.bounds.right(), px(792.));
    }

    #[test]
    fn center_and_align_offset() {
        let trigger = b(100., 100., 40., 40.);
        let panel = size(px(100.), px(20.));
        let top = resolve(trigger, panel, VIEW, Placement { side: Side::Top, align: Align::Center, ..Placement::default() });
        assert_eq!(top.bounds.origin, point(px(70.), px(74.)));

        let sub = resolve(
            trigger,
            panel,
            VIEW,
            Placement { side: Side::Right, align: Align::Start, offset: 4., align_offset: -8., margin: 8. },
        );
        assert_eq!(sub.bounds.origin, point(px(144.), px(92.)));
    }
}
