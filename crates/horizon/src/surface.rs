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
//! - **Wash** (keycap hover tint): a layer over the face.
//! - **Focus ring**: 2px, 1px outside the edge (CSS `outline: 2px; outline-offset: 1px`): radius + 3, inset −3.
//! - **Faded** (disabled): GPUI has no group opacity, `.opacity()` multiplies into every primitive, so drops and the
//!   ring under a translucent face would show through it. Faded, the base is one quad (the face, no shadows) and the
//!   ring is a border layer 1px outside, radius + 1, which does not overlap the face.
//!
//! Decorative layers have no listeners, so they take no hitbox: events reach the base element and its children.

use crate::depth::{Depth, Paint};
use gpui::{
    AnyElement, App, Div, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce, StyleRefinement, Styled,
    ViewElement, Window, div, linear_color_stop, linear_gradient, prelude::FluentBuilder, px, relative,
};
use smallvec::SmallVec;

pub struct Surface<E = Div> {
    depth: Depth,
    radius: f32,
    height: Option<f32>,
    overlay: Option<Hsla>,
    focus_ring: Option<Hsla>,
    faded: Option<f32>,
    base: E,
    children: SmallVec<[AnyElement; 2]>,
}

/// A surface painted with `depth`, corners `radius` px, on a plain `div`.
pub fn surface(depth: Depth, radius: f32) -> Surface {
    Surface::on(div(), depth, radius)
}

impl<E: Styled + ParentElement + IntoElement + 'static> Surface<E> {
    /// A surface painted on `base`: pass an interactive element (`div().id(..).on_click(..)`) to keep its listeners
    /// and state styles.
    pub fn on(base: E, depth: Depth, radius: f32) -> Self {
        Surface { depth, radius, height: None, overlay: None, focus_ring: None, faded: None, base, children: SmallVec::new() }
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

/// An absolute layer `outset` px outside the box with a border of `width`, its corners following the box's.
fn outline(radius: f32, outset: f32, width: f32, color: Hsla) -> Div {
    let o = px(-outset);
    layer().top(o).bottom(o).left(o).right(o).rounded(px(radius + outset)).border(px(width)).border_color(color)
}

impl<E: Styled + ParentElement + IntoElement + 'static> RenderOnce for Surface<E> {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Surface { depth, radius, height, overlay, focus_ring, faded, base, children } = self;
        let r = px(radius);

        let face = match (depth.face, depth.inset) {
            (Paint::Solid(fill), Some(inset)) => {
                let face_height = height.map_or(0., |h| h - 2.);
                let end = if face_height > 0. { (inset.size / face_height).min(1.) } else { 0.15 };
                Paint::Vertical { top: inset.color, bottom: fill, end }
            }
            (face, _) => face,
        };

        let base = base.relative().rounded(r);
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
                    .child(outline(radius, 1., 1., depth.ring))
            }
            (None, Some((split, left, right))) => base
                .bg(if depth.edge_top == depth.edge_bottom {
                    depth.edge_top.into()
                } else {
                    linear_gradient(180., linear_color_stop(depth.edge_top, 0.), linear_color_stop(depth.edge_bottom, 1.))
                })
                .shadow(depth.box_shadows())
                .child(layer().top(px(1.)).bottom(px(1.)).left_0().w(relative(split)).rounded_l(r).bg(left))
                .child(layer().top(px(1.)).bottom(px(1.)).right_0().w(relative(1. - split)).rounded_r(r).bg(right)),
            (None, None) => base
                .bg(face.background().expect("solid or vertical paint"))
                .shadow(Depth { face, ..depth }.box_shadows()),
        };

        base.when(faded.is_none(), |this| {
            this.when_some(overlay, |this, wash| this.child(layer().inset_0().rounded(r).bg(wash)))
        })
        .children(children)
        .when_some(focus_ring, |this, color| this.child(outline(radius, 3., 2., color)))
    }
}
