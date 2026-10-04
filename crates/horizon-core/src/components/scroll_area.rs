//! `ScrollArea` (web `foundations/ScrollArea.tsx`: Radix scroll area, `type="hover"`).
//!
//! A scroll container with a thin overlay thumb on each overflowing axis: a `w-2.5` track with `p-0.5`, so a 6px
//! `rounded-full` thumb 2px in from the edge, `fg/20`, `fg/35` under the pointer. The thumbs show while the pointer is
//! over the area and fade out (150 ms) 600 ms after it leaves (Radix `scrollHideDelay`); they take no layout.
//!
//! **Wraps gpui-base's [`Scrollbar`]** for geometry, thumb drag, track clicks and wheel bookkeeping, styled with the
//! HorizonUI colours. Two things it cannot do are added here: Radix `hover` visibility (gpui-base's `Hover` mode
//! reveals on hovering the *track*, not the area) and a fade owned by this component (gpui-base's fade timing is a
//! global `ScrollbarTheme` projection). So the bar always runs in `ScrollbarMode::Always` and the area fades the
//! thumb colour itself, keyed off its own hover.
//!
//! **State without an entity of the caller's:** `RenderOnce`; the scroll handle (unless the caller passes one with
//! [`ScrollArea::track_scroll`]) and the hover flag live in keyed element state under the area's id, and the thumbs
//! render in a small isolated view ([`crate::motion::isolated`]). Nothing here needs to be observed or driven by
//! the caller, so an `Entity` view would only add a handle to create and store.
//!
//! **Performance:** no frames while idle. Frames run only during the 150 ms fade (in the isolated thumb view; none
//! under reduced motion) and the hide delay is a timer, not frames. Scrolling notifies the owning view (GPUI's own
//! scroll listener), which tells the thumb view to repaint only when the offset or content size changed.
//!
//! **Long content:** don't put thousands of rows in [`ScrollArea::new`] (every child is laid out each frame). Use
//! [`ScrollArea::virtualized`] with a `list()` / `uniform_list()` child that scrolls itself; the area only overlays
//! the thumbs for its handle. Give the area a definite height (the list has no intrinsic one):
//!
//! ```ignore
//! let rows = ListState::new(count, ListAlignment::Top, px(200.));            // created once, kept by the view
//! ScrollArea::virtualized("log", rows.clone()).h(px(320.)).child(list(rows, render_row).size_full())
//! // or: ScrollArea::virtualized("files", handle.clone())
//! //         .child(uniform_list("files", count, render_rows).track_scroll(&handle).size_full())
//! ```

use crate::motion;
use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, App, Bounds, Context, ElementId, IntoElement, ParentElement, Pixels, Point, Refineable, Render,
    RenderOnce, ScrollHandle, Size, StyleRefinement, Styled, Task, Window, div, ease_in_out, prelude::*, px,
};
use gpui_base::{Scrollbar, ScrollbarHandle, ScrollbarMode};
use smallvec::SmallVec;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Web `transition-opacity duration-150`.
const FADE: Duration = Duration::from_millis(150);
/// Radix `scrollHideDelay` default: the thumbs stay this long after the pointer leaves.
const HIDE_DELAY: Duration = Duration::from_millis(600);
/// `w-2.5` track.
const TRACK: f32 = 10.;
/// `p-0.5` around the thumb.
const PAD: f32 = 2.;
/// Radix's minimum thumb length (18px) plus the track padding gpui-base subtracts from the thumb's length.
const MIN_THUMB: f32 = 18. + 2. * PAD;

/// Where the area's scroll position comes from.
enum Source {
    /// The area scrolls its children in its own viewport (caller-owned handle, or one kept in element state).
    Viewport(Option<ScrollHandle>),
    /// The child scrolls itself (`list()`, `uniform_list()`); the area overlays the thumbs for this handle.
    External(SharedHandle),
}

/// A type-erased [`ScrollbarHandle`] (gpui-base's `Scrollbar::new` wants `Clone`).
#[derive(Clone)]
struct SharedHandle(Rc<dyn ScrollbarHandle>);

impl ScrollbarHandle for SharedHandle {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.0.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.0.set_offset(offset)
    }

    fn content_size(&self) -> Size<Pixels> {
        self.0.content_size()
    }

    fn start_drag(&self) {
        self.0.start_drag()
    }

    fn end_drag(&self) {
        self.0.end_drag()
    }
}

#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    source: Source,
    max_height: Option<f32>,
    children: SmallVec<[AnyElement; 2]>,
    style: StyleRefinement,
}

impl ScrollArea {
    /// Scrolls its children (both axes, like the web viewport) inside the area's box.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self::with_source(id.into(), Source::Viewport(None))
    }

    /// The child scrolls itself and reports through `handle`: a `ListState` for `list()`, the
    /// `UniformListScrollHandle` a `uniform_list()` tracks, or any gpui-base [`ScrollbarHandle`]. Children are laid
    /// out to fill the area (give the area a height).
    pub fn virtualized(id: impl Into<ElementId>, handle: impl ScrollbarHandle + Clone) -> Self {
        Self::with_source(id.into(), Source::External(SharedHandle(Rc::new(handle))))
    }

    fn with_source(id: ElementId, source: Source) -> Self {
        ScrollArea { id, source, max_height: None, children: SmallVec::new(), style: StyleRefinement::default() }
    }

    /// Scroll with a handle the caller keeps (programmatic scrolling, reading the offset). Viewport areas only.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        if let Source::Viewport(slot) = &mut self.source {
            *slot = Some(handle.clone());
        }
        self
    }

    /// Web `maxHeight`: the area grows with its content up to this height, then scrolls.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl Styled for ScrollArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// `NamedChild(id, name)`: keys for the area's element state and parts.
fn part(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ScrollArea { id, source, max_height, children, style } = self;
        let hovered = window.use_keyed_state(part(&id, "hover"), cx, |_, _| Rc::new(Cell::new(false))).read(cx).clone();
        let (handle, content) = match source {
            Source::Viewport(handle) => {
                let handle = handle.unwrap_or_else(|| {
                    window.use_keyed_state(part(&id, "scroll"), cx, |_, _| ScrollHandle::new()).read(cx).clone()
                });
                let viewport = div()
                    .id(part(&id, "viewport"))
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&handle)
                    .when_some(max_height, |this, height| this.max_h(px(height)))
                    .children(children);
                (SharedHandle(Rc::new(handle)), smallvec::smallvec![viewport.into_any_element()])
            }
            Source::External(handle) => (handle, children),
        };

        let is_hovered = hovered.get();
        let offset = handle.offset();
        let size = handle.content_size();
        let thumbs = motion::isolated(
            part(&id, "thumbs"),
            StyleRefinement::default().absolute().inset_0(),
            window,
            cx,
            {
                let handle = handle.clone();
                move |_| Thumbs { handle, hovered: is_hovered, shown: false, fade: None, hide: None, offset, size }
            },
            move |thumbs: &mut Thumbs| {
                let changed = thumbs.hovered != is_hovered || thumbs.offset != offset || thumbs.size != size;
                thumbs.handle = handle;
                thumbs.hovered = is_hovered;
                thumbs.offset = offset;
                thumbs.size = size;
                changed
            },
        );

        let owner = window.current_view();
        let mut root = div().id(id).relative().overflow_hidden().on_hover(move |&now, _, cx| {
            if hovered.replace(now) != now {
                cx.notify(owner);
            }
        });
        root.style().refine(&style);
        root.children(content).child(thumbs)
    }
}

/// The overlay thumbs (an isolated view: its fade and gpui-base's hover/drag repaints stay here).
struct Thumbs {
    handle: SharedHandle,
    /// The pointer is over the area.
    hovered: bool,
    /// Target visibility: true while hovered, false once the hide delay ran out.
    shown: bool,
    /// The running fade: visibility when it started, and when. The fade is computed here rather than with
    /// `with_animation`, whose id would wrap the bar and reset gpui-base's drag/hover state on every restart.
    fade: Option<(f32, Instant)>,
    hide: Option<Task<()>>,
    /// The scroll offset and content size the thumbs were last drawn for; a change repaints them.
    offset: Point<Pixels>,
    size: Size<Pixels>,
}

impl Thumbs {
    /// Thumb visibility now (0 hidden .. 1 shown) and whether the fade still runs.
    fn visibility(&self) -> (f32, bool) {
        let target = if self.shown { 1. } else { 0. };
        let Some((from, start)) = self.fade else { return (target, false) };
        let t = start.elapsed().as_secs_f32() / FADE.as_secs_f32();
        if t >= 1. { (target, false) } else { (from + (target - from) * ease_in_out(t), true) }
    }

    /// Moves the target visibility; fades from where the thumbs are now (snaps under reduced motion).
    fn show(&mut self, shown: bool, reduced: bool) {
        let (now, _) = self.visibility();
        self.shown = shown;
        self.fade = (!reduced).then(|| (now, Instant::now()));
    }
}

impl Render for Thumbs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reduced = motion::reduced(cx);
        if self.hovered {
            self.hide = None;
            if !self.shown {
                self.show(true, reduced);
            }
        } else if self.shown && self.hide.is_none() {
            self.hide = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(HIDE_DELAY).await;
                this.update(cx, |thumbs, cx| {
                    if !thumbs.hovered && thumbs.shown {
                        thumbs.show(false, motion::reduced(cx));
                        cx.notify();
                    }
                })
                .ok();
            }));
        }

        let (k, fading) = self.visibility();
        if fading {
            window.request_animation_frame();
        }
        let fg = cx.theme().color.fg;
        let (rest, hover) = (fg.opacity(0.2 * k), fg.opacity(0.35 * k));
        Scrollbar::new(&self.handle).id("thumbs").mode(ScrollbarMode::Always).styles(|styles| {
            styles
                .track(|track| track.width(px(TRACK)))
                .thumb(|thumb| {
                    thumb.bg(rest).width(px(TRACK - 2. * PAD)).inset(px(PAD)).radius(px(TRACK)).min_length(px(MIN_THUMB))
                })
                .thumb_hover(|thumb| thumb.bg(hover))
                .thumb_active(|thumb| thumb.bg(hover))
        })
    }
}
