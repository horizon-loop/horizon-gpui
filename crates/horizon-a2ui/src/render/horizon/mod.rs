//! Renderers for the HorizonUI catalog's own components (the Basic Catalog's 18, including the six the HorizonUI
//! catalog extends, are in [`super::basic`]): layout, actions and inputs in [`controls`]; data, feedback and
//! navigation in [`data`]; the AI components in [`agents`].

mod agents;
mod controls;
mod data;

use gpui::{AnyElement, Context, Window};

use super::{A2uiSurface, Node};

/// Draws `node` when it is a HorizonUI catalog component.
pub fn render(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> Option<AnyElement> {
    controls::render(view, node, window, cx)
        .or_else(|| data::render(view, node, window, cx))
        .or_else(|| agents::render(view, node, window, cx))
}
