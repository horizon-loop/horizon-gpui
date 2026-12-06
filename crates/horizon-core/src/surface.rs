//! `Surface`: paints a [`Depth`] recipe (port of GPUIX `foundations/Surface.tsx`, simplified by native GPUI).
//!
//! ```text
//!   base element ─ background = face
//!                · box shadows, bottom to top: wide drop, tight drop, 1px ring, inset lit top edge, inset bottom edge
//!     [split face halves]  [wash]  children…  [focus ring]
//! ```
//!
//! Native GPUI takes a list of box shadows per element, inset ones included, so the whole CSS `box-shadow` stack of a
//! HorizonUI surface lives on the surface's own element ([`Depth::box_shadows`]), as in CSS. GPUIX could paint one
//! outer shadow per element and needed a ring border layer, a full-size layer for the tight drop and a face layer
//! inset 1px to fake the edges: four elements where this paints one. Hover swaps the shadow list with one `.hover()`
//! style refinement ([`Surface::hover_depth`]).
//!
//! What still needs layers:
//! - **Split face** (AI gradient): GPUI gradients have two stops, so the face is two half layers inset 1px top and
//!   bottom over the edge colour.
//! - **Wash** (keycap hover tint, filled-button brightness): a layer over the face, static ([`Surface::overlay`]) or
//!   live ([`Surface::hover_overlay`], [`Surface::active_overlay`]: `group_hover` / `group_active` styles on the layer,
//!   so only GPUI's own hover and press tracking is involved).
//! - **Focus ring**: 2px, 1px outside the edge (CSS `outline: 2px; outline-offset: 1px`): radius + 3, inset −3.
//! - **Faded** (disabled): GPUI has no group opacity, `.opacity()` multiplies into every primitive, so drops and the
//!   ring under a translucent face would show through it. Faded, the base is one quad (the face, no shadows) and the
//!   ring is a border layer 1px outside, radius + 1, which does not overlap the face.
//! - **Translucent face** (the dark keycap: fg tints at 11% / 8%, composited over whatever surface is under it, as in
//!   CSS): drop and spread-ring shadows would paint under the face and show through it. The base element keeps only
//!   the inset shadows (lit edge over the face, as CSS paints them); the ring is a border layer 1px outside with
//!   radius plus 1 (a CSS spread), and the drops sit on a copy of the box inside a strip below it that clips them
//!   (`overflow_hidden`), so nothing lands under the face. The drops' faint spill up the sides, above the bottom
//!   edge, is lost (measured 1/255 off the web for the dark key's `0 1px 2px` black 25%). Both layers hide while the
//!   surface is pressed into its `active_depth` (CSS swaps the whole shadow stack).
//! - **Floating panel** ([`Surface::panel`]) with a translucent face (panel glass, [`crate::Panels`]): the wide drops
//!   of elevations 3 and 4 would show the strip's cut along the sides, so the drops are clipped around all four sides
//!   (a strip and a box copy each), and the ring and strips sit in a wrapper beside the base instead of inside it, so a
//!   base that clips its children (a scrolling list, a dialog's `overflow_hidden`) does not clip them. The wrapper is a
//!   column flex box: the base stretches across a stretching parent and shrinks to fit an anchored one, as it would
//!   alone. Opaque faces paint exactly as without `panel`.
//!
//! Pressed keycaps ([`Surface::active_depth`] with `sink`): while the pointer holds the surface, its face and shadows
//! swap to another recipe (`key` → `key_down`) and the surface sinks 1px (a relative `top` offset: moves nothing else,
//! as CSS `translateY(1px)`). [`Surface::sunk`] is the static twin for mocks.
//!
//! Decorative layers have no listeners, so they take no hitbox: events reach the base element and its children.

use crate::depth::{Depth, Paint};
use gpui::{
    AbsoluteLength, AnyElement, App, Corners, Div, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce, StatefulInteractiveElement,
    Stateful, StyleRefinement, Styled, ViewElement, Window, div, linear_color_stop, linear_gradient, prelude::FluentBuilder, px,
    relative,
};
use smallvec::SmallVec;

/// Group name of the surface's interactive base; the wash layer follows its hover and press.
const GROUP: &str = "hz-surface";

pub struct Surface<E = Div> {
    depth: Depth,
    radius: f32,
    height: Option<f32>,
    overlay: Option<Hsla>,
    hover_overlay: Option<Hsla>,
    active_overlay: Option<Hsla>,
    focus_ring: Option<Hsla>,
    faded: Option<f32>,
    sunk: bool,
    /// `active_depth` set: the translucent face's outer layers hide while pressed.
    active_swap: bool,
    /// A floating panel: a translucent face's drops go around all four sides, beside the base (module docs).
    panel: bool,
    corners: Corners<bool>,
    base: E,
    children: SmallVec<[AnyElement; 2]>,
}

/// Every corner rounded.
const ALL_CORNERS: Corners<bool> = Corners { top_left: true, top_right: true, bottom_right: true, bottom_left: true };

/// Rounds the `corners` of `element` by `radius` px and squares the others (web `rounded-l-none` and friends): the
/// per-corner twin of `.rounded(px(radius))`, for layers that must follow a surface's corners.
pub fn round_corners<E: Styled>(mut element: E, radius: f32, corners: Corners<bool>) -> E {
    let length = |on: bool| Some(AbsoluteLength::Pixels(px(if on { radius } else { 0. })));
    let radii = &mut element.style().corner_radii;
    radii.top_left = length(corners.top_left);
    radii.top_right = length(corners.top_right);
    radii.bottom_right = length(corners.bottom_right);
    radii.bottom_left = length(corners.bottom_left);
    element
}

/// A surface painted with `depth`, corners `radius` px, on a plain `div`.
pub fn surface(depth: Depth, radius: f32) -> Surface {
    Surface::on(div(), depth, radius)
}

impl<E: Styled + ParentElement + IntoElement + 'static> Surface<E> {
    /// A surface painted on `base`: pass an interactive element (`div().id(..).on_click(..)`) to keep its listeners
    /// and state styles.
    pub fn on(base: E, depth: Depth, radius: f32) -> Self {
        Surface {
            depth,
            radius,
            height: None,
            overlay: None,
            hover_overlay: None,
            active_overlay: None,
            focus_ring: None,
            faded: None,
            sunk: false,
            active_swap: false,
            panel: false,
            corners: ALL_CORNERS,
            base,
            children: SmallVec::new(),
        }
    }

    /// Border-box height in px. Sets the height and lets sunken recipes (`depth.inset`) place their shade, which
    /// fades over a fixed number of px rather than a fraction of the box.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self.base = self.base.h(px(height));
        self
    }

    /// A translucent wash over the face (keycap hover tint, filled-button brightness).
    pub fn overlay(mut self, color: Option<Hsla>) -> Self {
        self.overlay = color;
        self
    }

    /// The 2px focus ring 1px outside the edge, in `color` (the theme `focus-ring`, or an AI selection colour).
    pub fn focus_ring(mut self, color: Option<Hsla>) -> Self {
        self.focus_ring = color;
        self
    }

    /// Fades the whole surface to `opacity` as one layer would (disabled look): see the module docs.
    pub fn faded(mut self, opacity: Option<f32>) -> Self {
        self.faded = opacity;
        self
    }

    /// Which corners take the radius; the others are square, and every layer (washes, split face, faded ring, focus
    /// ring) follows. Attached button groups and split buttons square their inner corners.
    pub fn corners(mut self, corners: Corners<bool>) -> Self {
        self.corners = corners;
        self
    }

    /// Sinks the surface 1px (static pressed keycap, for mocks; live presses use [`Surface::active_depth`]).
    pub fn sunk(mut self, sunk: bool) -> Self {
        self.sunk = sunk;
        self
    }

    /// A floating panel (menu, list, popover, tooltip, palette, dialog): with a translucent face (panel glass) its
    /// drops are clipped around all four sides and painted beside the base, so a clipping base keeps them (module
    /// docs). No effect on an opaque face.
    pub fn panel(mut self, panel: bool) -> Self {
        self.panel = panel;
        self
    }
}

impl<E: Styled + ParentElement + IntoElement + InteractiveElement + 'static> Surface<E> {
    /// While the pointer is over the surface, paint `depth`'s drops, ring and edges instead; the face stays (Card
    /// hover: one elevation up, nothing moves). The base element needs an id: GPUI keeps hover in element state.
    /// Hovering notifies the view that owns the surface, which re-renders.
    pub fn hover_depth(mut self, depth: &Depth) -> Self {
        let shadows = depth.box_shadows();
        self.base = self.base.hover(move |style| style.shadow(shadows));
        self
    }

    /// A wash over the face while the pointer is over the surface and not pressing it (keycap hover tint). The base
    /// element needs an id.
    pub fn hover_overlay(mut self, color: Hsla) -> Self {
        self.hover_overlay = Some(color);
        self.base = self.base.group(GROUP);
        self
    }

    /// A wash over the face while the surface is pressed (filled-button `active:brightness-90`). The base element
    /// needs an id.
    pub fn active_overlay(mut self, color: Hsla) -> Self {
        self.active_overlay = Some(color);
        self.base = self.base.group(GROUP);
        self
    }
}

impl<E: Styled + ParentElement + IntoElement + StatefulInteractiveElement + 'static> Surface<E> {
    /// While the surface is pressed, paint `depth` (face and shadows) instead, and sink 1px when `sink` (keycaps).
    /// Solid and vertical faces only. The base element needs an id.
    pub fn active_depth(mut self, depth: &Depth, sink: bool) -> Self {
        let face = face_paint(depth, self.height);
        let background = face.background().expect("active_depth takes solid or vertical faces");
        let shadows = Depth { face, ..depth.clone() }.box_shadows();
        self.active_swap = true;
        self.base = self.base.group(GROUP).active(move |style| {
            let style = style.bg(background).shadow(shadows);
            if sink { style.top(px(1.)) } else { style }
        });
        self
    }
}

impl<E: Styled> Styled for Surface<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl<E> ParentElement for Surface<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// `#[derive(IntoElement)]` spelled out: the derive copies no trait bounds for the generic base.
impl<E: Styled + ParentElement + IntoElement + 'static> IntoElement for Surface<E> {
    type Element = ViewElement<Self>;

    #[track_caller]
    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

fn layer() -> Div {
    div().absolute()
}

/// An absolute layer `outset` px outside the box with a border of `width`, its corners following the box's (a square
/// corner stays square, as a CSS outline or spread shadow).
fn outline(radius: f32, corners: Corners<bool>, outset: f32, width: f32, color: Hsla) -> Div {
    let o = px(-outset);
    round_corners(layer().top(o).bottom(o).left(o).right(o), radius + outset, corners).border(px(width)).border_color(color)
}

/// The face as painted: sunken recipes (`depth.inset`) become a vertical gradient that reaches the fill after
/// `inset.size` px of the border-box `height` (15% of the box when the height is unknown).
fn face_paint(depth: &Depth, height: Option<f32>) -> Paint {
    match (depth.face, depth.inset) {
        (Paint::Solid(fill), Some(inset)) => {
            let face_height = height.map_or(0., |h| h - 2.);
            let end = if face_height > 0. { (inset.size / face_height).min(1.) } else { 0.15 };
            Paint::Vertical { top: inset.color, bottom: fill, end }
        }
        (face, _) => face,
    }
}

/// A translucent face's ring and drops, outside the box so none of it shows through the face (module docs): the drops
/// clipped to a strip below the box, or with `around` (floating panels) to strips on all four sides. Hidden while
/// pressed when `active_swap` (the press paints `active_depth`'s own shadows).
fn outer_layers(depth: &Depth, radius: f32, corners: Corners<bool>, active_swap: bool, around: bool) -> Vec<Stateful<Div>> {
    let hide = move |layer: Stateful<Div>| layer.when(active_swap, |this| this.group_active(GROUP, |style| style.invisible()));
    let mut layers = Vec::with_capacity(if around { 5 } else { 2 });
    // A clear ring (ghost keys) paints nothing: no layer.
    if !depth.ring_inset && depth.ring.a > 0. {
        layers.push(hide(outline(radius, corners, 1., 1., depth.ring).id("hz-ring")));
    }
    let drops = depth.outer_drops();
    if drops.is_empty() {
        return layers;
    }
    // How far the drops reach out of the box: offset, spread and three blur radii (GPUI's Gaussian sigma).
    let reach = drops
        .iter()
        .map(|s| f32::from(s.offset.y) + f32::from(s.spread_radius) + 3. * f32::from(s.blur_radius))
        .fold(0., f32::max)
        .ceil();
    let r = px(reach);
    // Each strip holds a copy of the box that only needs the real box's edge facing the strip and its corners: it
    // reaches 2 radii + reach into the box, far enough that the clipped drops are the real box's.
    let span = px(2. * radius + reach);
    let copy = || round_corners(layer(), radius, corners).shadow(drops.clone());
    let below = layer().top(relative(1.)).left(-r).right(-r).h(r).overflow_hidden();
    layers.push(hide(below.id("hz-drops").child(copy().left(r).right(r).bottom(relative(1.)).h(span))));
    if around {
        let above = layer().bottom(relative(1.)).left(-r).right(-r).h(r).overflow_hidden();
        layers.push(hide(above.id("hz-drops-top").child(copy().left(r).right(r).top(relative(1.)).h(span))));
        let left = layer().top_0().bottom_0().right(relative(1.)).w(r).overflow_hidden();
        layers.push(hide(left.id("hz-drops-left").child(copy().top_0().bottom_0().left(relative(1.)).w(span))));
        let right = layer().top_0().bottom_0().left(relative(1.)).w(r).overflow_hidden();
        layers.push(hide(right.id("hz-drops-right").child(copy().top_0().bottom_0().right(relative(1.)).w(span))));
    }
    layers
}

impl<E: Styled + ParentElement + IntoElement + 'static> RenderOnce for Surface<E> {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Surface {
            depth, radius, height, overlay, hover_overlay, active_overlay, focus_ring, faded, sunk, active_swap, panel,
            corners, base, children,
        } = self;
        // A floating panel's outer layers, painted beside the base (`Surface::panel`).
        let mut beside = None;
        let round = move |element: Div| round_corners(element, radius, corners);
        let left = Corners { top_right: false, bottom_right: false, ..corners };
        let right = Corners { top_left: false, bottom_left: false, ..corners };
        let face = face_paint(&depth, height);

        let base = round_corners(base.relative(), radius, corners).when(sunk, |this| this.top(px(1.)));
        let base = match (faded, face.split_halves()) {
            (Some(opacity), split) => {
                // One quad: the face (the left colour of a split face), no shadows; the ring as a layer outside the
                // face. Fading the shadows with the face instead (per-primitive opacity) darkens the face where they
                // lie under it: measured 6/255 light, 3/255 dark off the web, versus 1/255 for the one quad, whose only
                // miss is the web's faint 45% drop outside the box.
                let fill = split.map_or_else(|| face.background(), |(_, left, _)| Some(left));
                base.opacity(opacity)
                    .when_some(fill, |this, fill| this.bg(fill))
                    .shadow_none()
                    .when(depth.ring.a > 0., |this| {
                        this.child(outline(radius, corners, if depth.ring_inset { 0. } else { 1. }, 1., depth.ring))
                    })
            }
            (None, Some((split, left_face, right_face))) => base
                .bg(if depth.edge_top == depth.edge_bottom {
                    depth.edge_top.into()
                } else {
                    linear_gradient(180., linear_color_stop(depth.edge_top, 0.), linear_color_stop(depth.edge_bottom, 1.))
                })
                .shadow(depth.box_shadows())
                .child(round_corners(layer().top(px(1.)).bottom(px(1.)).left_0().w(relative(split)), radius, left).bg(left_face))
                .child(round_corners(layer().top(px(1.)).bottom(px(1.)).right_0().w(relative(1. - split)), radius, right).bg(right_face)),
            (None, None) => {
                let outer =
                    if depth.translucent() { outer_layers(&depth, radius, corners, active_swap, panel) } else { Vec::new() };
                let base = base.bg(face.background().expect("solid or vertical paint")).shadow(Depth { face, ..depth }.box_shadows());
                if panel && !outer.is_empty() {
                    beside = Some(outer);
                    base
                } else {
                    base.children(outer)
                }
            }
        };

        let live_wash = (faded.is_none() && (hover_overlay.is_some() || active_overlay.is_some())).then(|| {
            // Hover wash hidden while pressed (CSS `:hover:not(:active)`), replaced by the press wash if any.
            let pressed = active_overlay.unwrap_or(gpui::transparent_black());
            round(div())
                .id("hz-wash")
                .absolute()
                .inset_0()
                .when_some(hover_overlay, |this, wash| this.group_hover(GROUP, move |style| style.bg(wash)))
                .group_active(GROUP, move |style| style.bg(pressed))
        });

        let surface = base
            .when(faded.is_none(), |this| this.when_some(overlay, |this, wash| this.child(round(layer().inset_0()).bg(wash))))
            .children(live_wash)
            .children(children)
            .when_some(focus_ring, |this, color| this.child(outline(radius, corners, 3., 2., color)));
        match beside {
            Some(layers) => div().relative().flex().flex_col().child(surface).children(layers).into_any_element(),
            None => surface.into_any_element(),
        }
    }
}
