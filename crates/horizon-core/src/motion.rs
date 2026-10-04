//! Motion helpers: the isolated animated view pattern and the reduced-motion switch.
//!
//! # Isolated animated views
//! Anything that animates renders in its own small entity, embedded with a fixed-size `.cached(..)` style, and
//! requests frames only while it animates. [`isolated`] does the plumbing (Zeron `MiniSpinner`,
//! `/tmp/zeron/crates/ui/src/loaders.rs:197-224`): the entity lives in element state keyed by an id, is created
//! once, and is updated in place when the caller's props change.
//!
//! What it buys, measured against GPUI 0.3.7's invalidation (`window.rs:2148-2160`, `view.rs:484-511`): an animation
//! frame notifies the animated entity, which marks it **and its ancestor views** dirty. The ancestors re-render; a
//! cached view among the ancestors' other children stays reused, the animated view's own subtree is the only extra
//! work. So isolation pays when the animated view sits under a small view, beside cached siblings (a spinner in a
//! button in a cached toolbar beside a cached page). It does not stop the view that owns it from re-rendering.
//!
//! The animated view decides whether to request frames: [`reduced`] true means render the resting state and request
//! nothing (0 frames); otherwise `with_animation` (frames only until done) or `.repeat()` (while visible).

use crate::theme::ActiveTheme;
use gpui::{AnyElement, App, AppContext, Context, ElementId, Entity, IntoElement, Render, StyleRefinement, Window};

/// Motion off: the theme's `reduced_motion` option or the platform setting (`App::reduce_motion`, which
/// `gpui_base::init` reads from macOS "Reduce motion").
pub fn reduced(cx: &App) -> bool {
    cx.theme().reduced_motion || cx.reduce_motion()
}

/// Embeds an animated view of type `V` keyed by `id` (unique among its siblings), cached at `style`, which must give
/// a definite size (`.size(..)`, or `.absolute().inset_0()` to cover the parent). `init` creates the view on first
/// render; `update` runs on every later render with the current view and returns whether it changed (the view is
/// notified only then).
pub fn isolated<V: Render>(
    id: impl Into<ElementId>,
    style: StyleRefinement,
    window: &mut Window,
    cx: &mut App,
    init: impl FnOnce(&mut Context<V>) -> V,
    update: impl FnOnce(&mut V) -> bool,
) -> AnyElement {
    let view = window.with_global_id(id.into(), |global_id, window| {
        window.with_element_state(global_id, |previous: Option<Entity<V>>, _| {
            let view = match previous {
                Some(view) => {
                    view.update(cx, |view, cx| {
                        if update(view) {
                            cx.notify();
                        }
                    });
                    view
                }
                None => cx.new(init),
            };
            (view.clone(), view)
        })
    });
    view.cached(style).into_any_element()
}
