//! Shared parts of every disclosure (Collapsible, Accordion): the port of web `overlays/disclosure.ts` and
//! `hz-collapsible-motion`.
//!
//! - **Content motion**: CSS animates the content height between 0 and its natural (Radix-measured) height with
//!   opacity, open `dur-3`, close `dur-2`, `--hz-ease-out`. GPUI animates numbers, not `auto`, so the content sits in a
//!   clip whose inner box keeps its natural height; the clip records the inner height every frame it is painted
//!   (`on_children_prepainted`, no notify) and, while a transition runs, takes `natural * progress` with the same
//!   opacity. Settled open content has no clip (it follows content changes); closed content is not rendered (Radix
//!   without `forceMount`). The first frame of a first opening has no measurement yet and is 0 high, which is
//!   where the curve starts anyway.
//! - **Chevron**: one svg turned with a `Transformation` (CSS `rotate(90deg)` / `rotate(180deg)` over `dur-1`).
//! - Frames are requested only while a transition runs, in the owning view (a disclosure toggles on input, for at
//!   most 260 ms); reduced motion jumps (0 frames).

use crate::motion::{Transition, animate};
use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, ParentElement, Pixels, Styled, Svg, Transformation, Window, div,
    px, radians,
};
use horizon_core::ActiveTheme;
use horizon_core::components::{IconName, icon_svg};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

/// Group name of a disclosure header: its chevron follows the header's hover colour.
pub(crate) const HEADER_GROUP: &str = "hz-disclosure";

/// How the disclosed content renders this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Expand {
    Hidden,
    Open,
    /// Transitioning: clip at `natural height * progress`, faded by `progress`.
    Clip(f32),
}

/// One disclosure's motion this frame.
pub(crate) struct Phase {
    /// Chevron turn: 0 closed, 1 open.
    pub chevron: f32,
    pub content: Expand,
    natural: Rc<Cell<f32>>,
}

struct DisclosureMotion {
    content: Transition,
    chevron: Transition,
    natural: Rc<Cell<f32>>,
}

/// The motion of the disclosure keyed by `id` for `open`: starts a transition when `open` changed since the last
/// frame (never on the first frame), and requests frames while it runs.
pub(crate) fn phase(id: ElementId, open: bool, window: &mut Window, cx: &mut App) -> Phase {
    let animate = animate(cx);
    let d = cx.theme().duration;
    let target = if open { 1. } else { 0. };
    let state = window.use_keyed_state(id, cx, |_, _| DisclosureMotion {
        content: Transition::settled(target),
        chevron: Transition::settled(target),
        natural: Rc::new(Cell::new(0.)),
    });
    let now = Instant::now();
    state.update(cx, |s, _| {
        s.content.set(target, if open { d.d3 } else { d.d2 }, animate, now);
        s.chevron.set(target, d.d1, animate, now);
        let progress = s.content.progress(window, now);
        let chevron = s.chevron.progress(window, now);
        let content = if s.content.running() {
            Expand::Clip(progress)
        } else if open {
            Expand::Open
        } else {
            Expand::Hidden
        };
        Phase { chevron, content, natural: s.natural.clone() }
    })
}

impl Phase {
    /// The disclosed content for this frame, or nothing while closed.
    pub(crate) fn content(&self, children: impl IntoIterator<Item = AnyElement>) -> Option<AnyElement> {
        let natural = self.natural.clone();
        let record = move |bounds: Vec<Bounds<Pixels>>, _: &mut Window, _: &mut App| {
            if let Some(inner) = bounds.first() {
                natural.set(inner.size.height / px(1.));
            }
        };
        let inner = div().flex().flex_col().flex_none().children(children);
        let clip = div().flex().flex_col().on_children_prepainted(record).child(inner);
        match self.content {
            Expand::Hidden => None,
            Expand::Open => Some(clip.into_any_element()),
            Expand::Clip(progress) => Some(
                clip.flex_none()
                    .overflow_hidden()
                    .h(px(self.natural.get() * progress))
                    .opacity(progress)
                    .into_any_element(),
            ),
        }
    }
}

/// A disclosure chevron: `icon` turned by `open_degrees * turn` around its centre.
pub(crate) fn chevron(icon: IconName, size: f32, open_degrees: f32, turn: f32) -> Svg {
    let svg = icon_svg(icon, px(size));
    if turn == 0. {
        svg
    } else {
        svg.with_transformation(Transformation::rotate(radians(open_degrees.to_radians() * turn)))
    }
}
