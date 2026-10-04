//! The blinking caret (web `hz-animate-caret`: `hz-caret 1.05s steps(1) infinite`, keyframes 0-45% opaque, 50-95%
//! transparent). With `steps(1)` the caret is simply on for 525 ms and off for 525 ms, so it needs **two frames per
//! cycle**, not an animation frame per vsync: a timer flips it. It renders in its own small cached view
//! ([`motion::isolated`]), and blinks only while `active` (its editor is focused) and motion is on; otherwise it
//! rests visible and schedules nothing.

use gpui::{
    AnyElement, App, Context, ElementId, Hsla, IntoElement, Render, StyleRefinement, Styled, Task, Window, div, px,
};
use horizon_core::motion;
use std::time::Duration;

/// Half of the web's 1.05 s cycle.
const HALF: Duration = Duration::from_millis(525);

/// What the caret paints: a solid bar or block, or an outline (the terminal's unfocused block).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum CaretLook {
    Fill(Hsla),
    Outline(Hsla),
}

pub(crate) struct Caret {
    look: CaretLook,
    radius: f32,
    active: bool,
    on: bool,
    task: Option<Task<()>>,
}

impl Render for Caret {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let blink = self.active && !motion::reduced(cx);
        if !blink {
            self.task = None;
            self.on = true;
        } else if self.task.is_none() {
            self.task = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(HALF).await;
                    if this
                        .update(cx, |caret, cx| {
                            caret.on = !caret.on;
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }));
        }
        let bar = div().size_full().rounded(px(self.radius));
        if !self.on {
            return bar;
        }
        match self.look {
            CaretLook::Fill(color) => bar.bg(color),
            CaretLook::Outline(color) => bar.border(px(1.)).border_color(color),
        }
    }
}

/// A caret of `width × height` px at the current position (the caller places it), keyed by `id`.
pub(crate) fn caret(
    id: impl Into<ElementId>,
    look: CaretLook,
    radius: f32,
    active: bool,
    style: StyleRefinement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    motion::isolated(
        id,
        style,
        window,
        cx,
        |_| Caret { look, radius, active, on: true, task: None },
        |caret: &mut Caret| {
            let changed = caret.look != look || caret.active != active || caret.radius != radius;
            if changed {
                caret.look = look;
                caret.radius = radius;
                if caret.active != active {
                    caret.active = active;
                    caret.on = true;
                    caret.task = None;
                }
            }
            changed
        },
    )
}
