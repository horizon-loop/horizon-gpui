//! How ChatMessage draws an assistant turn's tool calls. The web renders `ToolRunGroup`, which lives in
//! `horizon-agents`; agents depends on this crate (for [`ToolRunData`]), so the group is installed here at startup
//! instead of named: `horizon_agents::init(cx)` calls [`set_tool_calls_renderer`]. Without one, tool calls take no
//! space.

use crate::ToolRunData;
use gpui::{AnyElement, App, ElementId, Global, Window};
use std::rc::Rc;

/// `(id, calls, animated, window, cx)`: `animated` false = the resting frame (no spinners or shimmer frames).
type Renderer = Rc<dyn Fn(ElementId, &[ToolRunData], bool, &mut Window, &mut App) -> AnyElement>;

struct ToolCallsRenderer(Renderer);

impl Global for ToolCallsRenderer {}

/// Installs the element ChatMessage shows for a turn's tool calls (`id` is unique per message; `animated` false asks
/// for the resting frame, as in a gallery at rest).
pub fn set_tool_calls_renderer(
    cx: &mut App,
    render: impl Fn(ElementId, &[ToolRunData], bool, &mut Window, &mut App) -> AnyElement + 'static,
) {
    cx.set_global(ToolCallsRenderer(Rc::new(render)));
}

/// The installed tool-calls element, if a renderer is installed and `calls` is not empty.
pub fn render_tool_calls(
    id: ElementId,
    calls: &[ToolRunData],
    animated: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if calls.is_empty() {
        return None;
    }
    let render = cx.try_global::<ToolCallsRenderer>()?.0.clone();
    Some(render(id, calls, animated, window, cx))
}

/// Whether a tool-calls renderer is installed (tool calls take no space without one).
pub fn has_tool_calls_renderer(cx: &App) -> bool {
    cx.has_global::<ToolCallsRenderer>()
}
