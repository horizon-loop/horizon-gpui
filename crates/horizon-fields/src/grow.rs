//! Wells whose height follows their content (TextArea rows, TagInput chip lines). Core's `Well` takes a definite
//! height (`Well::height`, "growing wells"); this measures the content and feeds it back.
//!
//! The content sits in an absolutely positioned box at the well's top (out of the flow, so the well's own height
//! never constrains it). After it prepaints, its height is compared with the one the well used; a change is applied
//! by notifying the owning view after the frame (a notify during a draw would not schedule another frame, gpui
//! `window.rs` `invalidate_view`). Only content height changes cost a frame: typing that adds a row, a chip line.

use gpui::{AnyElement, App, Div, IntoElement, ParentElement, Render, Styled, WeakEntity, div};
use std::cell::Cell;
use std::rc::Rc;

#[derive(Default)]
pub(crate) struct Grow {
    /// The content's last measured height.
    measured: Rc<Cell<Option<f32>>>,
    /// The height the well was last rendered with.
    used: Rc<Cell<f32>>,
}

impl Grow {
    /// The well height for this render: the measured content, else `estimate` (the first frame).
    pub(crate) fn height(&self, estimate: f32) -> f32 {
        let height = self.measured.get().unwrap_or(estimate);
        self.used.set(height);
        height
    }

    /// Wraps `content` in the measured absolute box; `owner` re-renders when the height differs from the one used.
    pub(crate) fn content<V: Render>(&self, content: Div, owner: WeakEntity<V>) -> AnyElement {
        let measured = self.measured.clone();
        let used = self.used.clone();
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .on_children_prepainted(move |bounds, _, cx: &mut App| {
                let Some(height) = bounds.first().map(|b| b.size.height.as_f32()) else { return };
                measured.set(Some(height));
                if (used.get() - height).abs() < 0.5 {
                    return;
                }
                used.set(height);
                let owner = owner.clone();
                cx.defer(move |cx| {
                    let _ = owner.update(cx, |_, cx| cx.notify());
                });
            })
            .child(content)
            .into_any_element()
    }
}
