//! `Surface`: paints a [`Depth`] recipe. This is the foundation slice's version: ring, edges, face (solid, vertical,
//! split, inset) and both drops. Interaction layers (hover wash, focus ring, press lift, faded opacity) belong to the
//! components slice.
//!
//! ```text
//!   ┌ outer ─ background = edge gradient · drop shadows [wide, tight] ┐
//!   │ ─ lit top edge (1px band of the edge gradient)                  │
//!   │   face (absolute, inset 1px top and bottom)                     │
//!   │ ─ bottom edge                                                   │
//!   └─────────────────────────────────────────────────────────────────┘
//!   + ring: 1px border on an absolute layer 1px outside the box (CSS `box-shadow: 0 0 0 1px` takes no layout space,
//!     and a GPUI spread shadow cannot grow its corner radius the way CSS does)
//! ```
//!
//! Decorative layers have no listeners, so they take no hitbox: events reach the outer element and its children.

use crate::depth::{Depth, Paint};
use gpui::{
    AnyElement, App, Div, IntoElement, ParentElement, RenderOnce, StyleRefinement, Styled, Window, div,
    linear_color_stop, linear_gradient, prelude::FluentBuilder, px, relative,
};
use smallvec::SmallVec;

#[derive(IntoElement)]
pub struct Surface {
    depth: Depth,
    radius: f32,
    height: Option<f32>,
    base: Div,
    children: SmallVec<[AnyElement; 2]>,
}

/// A surface painted with `depth`, corners `radius` px.
pub fn surface(depth: Depth, radius: f32) -> Surface {
    Surface { depth, radius, height: None, base: div(), children: SmallVec::new() }
}

impl Surface {
    /// Border-box height in px. Sets the height and lets sunken recipes (`depth.inset`) place their shade, which
    /// fades over a fixed number of px rather than a fraction of the box.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self.base = self.base.h(px(height));
        self
    }
}

impl Styled for Surface {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for Surface {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn layer() -> Div {
    div().absolute()
}

impl RenderOnce for Surface {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Surface { depth, radius, height, base, children } = self;
        let r = px(radius);

        let edges = if depth.edge_top == depth.edge_bottom {
            depth.edge_top.into()
        } else {
            linear_gradient(180., linear_color_stop(depth.edge_top, 0.), linear_color_stop(depth.edge_bottom, 1.))
        };

        let face = match (depth.face, depth.inset) {
            (Paint::Solid(fill), Some(inset)) => {
                let face_height = height.map_or(0., |h| h - 2.);
                let end = if face_height > 0. { (inset.size / face_height).min(1.) } else { 0.15 };
                Paint::Vertical { top: inset.color, bottom: fill, end }
            }
            (face, _) => face,
        };
        // A solid face matching both edges is already painted by the outer background.
        let face_is_background =
            matches!(face, Paint::Solid(fill) if fill == depth.edge_top && fill == depth.edge_bottom);

        let shadows: Vec<_> = depth.shadow.into_iter().chain(depth.tight).collect();

        base.relative()
            .rounded(r)
            .bg(edges)
            .when(!shadows.is_empty(), |this| this.shadow(shadows))
            .when(!face_is_background, |this| match face.split_halves() {
                Some((split, left, right)) => this
                    .child(layer().top(px(1.)).bottom(px(1.)).left_0().w(relative(split)).rounded_l(r).bg(left))
                    .child(layer().top(px(1.)).bottom(px(1.)).right_0().w(relative(1. - split)).rounded_r(r).bg(right)),
                None => this.child(
                    layer()
                        .top(px(1.))
                        .bottom(px(1.))
                        .left_0()
                        .right_0()
                        .rounded(r)
                        .bg(face.background().expect("solid or vertical paint")),
                ),
            })
            .children(children)
            .child(
                layer()
                    .top(px(-1.))
                    .bottom(px(-1.))
                    .left(px(-1.))
                    .right(px(-1.))
                    .rounded(px(radius + 1.))
                    .border_1()
                    .border_color(depth.ring),
            )
    }
}
