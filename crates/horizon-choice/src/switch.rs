//! `Switch` (web `inputs/Switch.tsx` + `inputs/choice.ts`; GPUIX `inputs/Switch.tsx`).
//!
//! **Controlled, stateless.** The owner keeps the value: [`Switch::checked`] in, [`Switch::on_change`] out with the
//! next value (click on the track or the label, Space or Enter while focused).
//!
//! Web look: a row `inline-flex items-center gap-2 text-hz-md text-hz-fg`; the track `rounded-full p-0.5`, md
//! `h-5 w-9` / sm `h-4 w-7`; off = `hz-well ring-1 ring-hz-line-strong`, on = `bg-hz-accent shadow-hz-well`. The
//! thumb (`bg-hz-thumb shadow-hz-thumb`, md 16 / sm 12) slides 260ms on `--hz-ease-spring`. Live hover: off darkens
//! the well 12% toward `fg`, on brightens 10% (`brightness-110`, the track; the white thumb barely changes); press
//! scales track and thumb to 90% (`active:scale-90`) inside the fixed slot, so nothing moves. Disabled: 45%; the
//! thumb is pre-composited over the canvas (opaque) because GPUI fades each primitive on its own and a 45% thumb
//! over a 45% track would be tinted by the track.
//!
//! The thumb slides in a tiny isolated view (frames only during the 260ms after a change, none with reduced motion).
//! Its geometry is relative to the track, so the pressed (smaller) track scales it with no re-render.

use crate::look::{
    DISABLED, PRESSED, Tween, brightness, faded_over, faded_shadows, off_hover, off_shadows, thumb_face,
    thumb_shadows, well_shadows,
};
use gpui::{
    App, Context, CursorStyle, ElementId, Hsla, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StyleRefinement, Styled, Toggled, Window, div, prelude::*, px, relative,
};
use horizon_core::interaction::{self, ControlState};
use horizon_core::{ActiveTheme, Size, motion};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// The thumb's spring (`duration-[260ms]`).
const SLIDE: Duration = Duration::from_millis(260);
/// Track padding (`p-0.5`).
const INSET: f32 = 2.;
const GROUP: &str = "hz-switch";

type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    size: Size,
    label: Option<SharedString>,
    disabled: bool,
    state: Option<ControlState>,
    aria_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl Switch {
    /// Off, medium, no label. `id` is the row's element id and focus key: stable and unique among siblings.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Switch {
            id: id.into(),
            checked: false,
            size: Size::Md,
            label: None,
            disabled: false,
            state: None,
            aria_label: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The controlled value.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// `Sm` (28×16) or `Md` (36×20, default); `Lg` renders as `Md` (the web has two sizes).
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// The label beside the track (web children); clicking it toggles.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Faded to 45%, not focusable, no changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Renders a hover, pressed or focused look statically (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Accessible name when there is no visible label.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Click (track or label), Space or Enter while focused: called with the next value. Not called while disabled.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for Switch {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Track and thumb edges in px for a size.
fn geometry(size: Size) -> (f32, f32, f32) {
    match size {
        Size::Sm => (28., 16., 12.),
        Size::Md | Size::Lg => (36., 20., 16.),
    }
}

/// The thumb's isolated view: covers the track; the thumb is placed and sized as fractions of it.
struct SwitchThumb {
    position: Tween,
    geometry: (f32, f32, f32),
    /// Disabled: the canvas the opaque thumb is pre-composited over.
    faded: Option<Hsla>,
}

impl Render for SwitchThumb {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (position, moving) = self.position.sample();
        if moving {
            window.request_animation_frame();
        }
        // The thumb travels from `INSET` to `w - INSET - thumb` (fractions of the track width).
        let (w, h, thumb) = self.geometry;
        let left = (INSET + position * (w - 2. * INSET - thumb)) / w;
        div().size_full().relative().child(
            div()
                .absolute()
                .top(relative(INSET / h))
                .left(relative(left))
                .w(relative(thumb / w))
                .h(relative(thumb / h))
                .rounded_full()
                .bg(thumb_face(self.faded))
                .shadow(thumb_shadows(self.faded.is_some())),
        )
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Switch { id, checked, size, label, disabled, state, aria_label, on_change, style } = self;
        let focus = (!disabled).then(|| interaction::focus(&id, window, cx));
        let animate = !motion::reduced(cx);
        let theme = cx.theme();
        let c = &theme.color;
        let live = !disabled && state.is_none();
        let (w, h, thumb) = geometry(size);
        let scale = if state == Some(ControlState::Pressed) { PRESSED } else { 1. };

        let (rest_bg, hover_bg, shadows) = if checked {
            (c.accent, brightness(c.accent, 1.1), well_shadows(theme))
        } else {
            (c.well, off_hover(theme), off_shadows(theme))
        };
        let faded = disabled.then_some(c.canvas);
        // Disabled: an opaque face (see `look::faded_shadows`), so the thumb inside is not tinted by the track.
        let (bg, shadows) = match faded {
            Some(canvas) => (faded_over(rest_bg, canvas), faded_shadows(shadows)),
            None if state == Some(ControlState::Hover) => (hover_bg, shadows),
            None => (rest_bg, shadows),
        };
        let focus_ring = (focus.as_ref().is_some_and(|f| f.visible) || state == Some(ControlState::Focused))
            .then(|| interaction::focus_ring(h / 2., c.focus_ring));
        let (md, fg) = (theme.text.md, c.fg);

        let target = if checked { 1. } else { 0. };
        let thumb_view = motion::isolated(
            ElementId::NamedChild(Arc::new(id.clone()), "thumb".into()),
            StyleRefinement::default().absolute().inset_0(),
            window,
            cx,
            |_| SwitchThumb { position: Tween::at(target, SLIDE), geometry: (w, h, thumb), faded },
            |view: &mut SwitchThumb| {
                let changed =
                    view.position.target() != target || view.geometry != (w, h, thumb) || view.faded != faded;
                view.position.set(target, animate);
                view.geometry = (w, h, thumb);
                view.faded = faded;
                changed
            },
        );

        let mut track = div()
            .id("track")
            .relative()
            .flex_none()
            .w(px(w * scale))
            .h(px(h * scale))
            .rounded_full()
            .bg(bg)
            .shadow(shadows)
            .child(thumb_view)
            .children(focus_ring);
        if live {
            track = track
                .group_hover(GROUP, move |style| style.bg(hover_bg))
                .group_active(GROUP, move |style| style.w(px(w * PRESSED)).h(px(h * PRESSED)));
        }
        let slot = div().w(px(w)).h(px(h)).flex_none().flex().items_center().justify_center().child(track);

        let mut row = div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(8.))
            .flex_none()
            .text_size(px(md.size))
            .line_height(px(md.line_height))
            .text_color(fg)
            .role(Role::Switch)
            .aria_toggled(if checked { Toggled::True } else { Toggled::False })
            .when_some(aria_label.or_else(|| label.clone()), |this, label| this.aria_label(label))
            .cursor(if disabled { CursorStyle::OperationNotAllowed } else { CursorStyle::PointingHand })
            .when(!disabled, |this| this.group(GROUP))
            .when_some(focus.as_ref(), |this, focus| this.track_focus(&focus.handle))
            .when_some(on_change.filter(|_| !disabled), |this, handler| {
                this.on_click(move |_, window, cx| handler(&!checked, window, cx))
            });
        row.style().refine(&style);
        row.child(slot).children(label.map(|label| div().when(disabled, |this| this.opacity(DISABLED)).child(label)))
    }
}
