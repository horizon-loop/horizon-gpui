//! `Slider` (web `inputs/Slider.tsx`; GPUIX `inputs/Slider.tsx`).
//!
//! **Stateful** (an entity, the `TextField` pattern): it keeps its values while a drag runs and the drag itself.
//! Create it once, `cx.new(|cx| Slider::new(cx).value([0.7]))`, embed `slider.clone()`. Each change the user makes is
//! reported once, through [`Slider::on_change`] and [`SliderEvent::Change`] (for `cx.subscribe`); the end of a drag or
//! a key step also emits [`SliderEvent::Commit`] (web `onValueCommit`). Controlled owners call
//! [`Slider::set_value`], which emits nothing. One value is a single slider, two a range.
//!
//! Web look: a row `flex w-full min-w-40 items-center gap-3`; the root `relative h-4 flex-1`; the track `h-1
//! rounded-full bg-hz-well shadow-hz-well`, the range on it in `accent` (or the AI gradient, `bg-hz-ai`) at the raw
//! percentages, 4px `line-strong` marks; thumbs `size-3.5 rounded-full bg-hz-thumb shadow-hz-thumb` whose centres
//! travel from 7px to width − 7px (Radix keeps thumbs in bounds); hover and press grow a thumb 10%; while dragging or
//! keyboard focused a value bubble (`bg-hz-ink-fill text-hz-xs text-hz-on-ink shadow-hz-2 rounded-hz-chip px-1.5
//! py-0.5`) floats 6px above the thumb. The readout (`min-w-8 text-right font-mono text-hz-sm text-hz-fg-muted`)
//! sits right of the track. Disabled: 45%; the range, marks and thumbs are pre-composited over the canvas (opaque),
//! because GPUI fades each primitive on its own and a translucent range would be tinted by the well under it.
//!
//! Behaviour (Radix Slider): pressing the track jumps the nearest thumb there and keeps dragging (GPUI drag, so the
//! pointer may leave the slider); the pressed thumb takes focus. Arrows step (Right/Up up, Left/Down down),
//! PageUp/PageDown and Shift+arrows step by ten, Home/End jump to the ends. Range thumbs cannot pass each other.
//!
//! Not ported: the 160ms spring on the thumb's 10% growth and the bubble's fade-in (both snap).

use crate::look::{DISABLED, faded_over, faded_shadows, thumb_face, thumb_shadows, well_shadows};
use gpui::{
    App, Bounds, Context, CursorStyle, DragMoveEvent, Empty, EventEmitter, FocusHandle, Hsla, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Pixels, Render, Role, SharedString, Styled, Window,
    canvas, div, prelude::*, px, relative,
};
use horizon_core::ActiveTheme;
use horizon_core::depth::Paint;
use horizon_core::interaction::{self, ControlState};
use std::cell::Cell;
use std::rc::Rc;

/// Thumb edge (web `size-3.5`), root height (`h-4`), track height (`h-1`) in px.
const THUMB: f32 = 14.;
const HALF: f32 = THUMB / 2.;
const ROOT_H: f32 = 16.;
const TRACK_H: f32 = 4.;
/// Web `hover:scale-110 active:scale-110`.
const GROW: f32 = 1.1;

/// Range fill (web `tone`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SliderTone {
    #[default]
    Accent,
    /// The AI gradient (`bg-hz-ai`).
    Ai,
}

/// What the user did, once per change.
#[derive(Clone, Debug, PartialEq)]
pub enum SliderEvent {
    /// The values changed (drag, press, keys).
    Change(Vec<f32>),
    /// A drag ended or a key step landed (web `onValueCommit`).
    Commit(Vec<f32>),
}

type ChangeHandler = Rc<dyn Fn(&[f32], &mut Window, &mut App) + 'static>;
type Format = Rc<dyn Fn(f32) -> SharedString + 'static>;

/// The drag payload: which slider is being dragged (several may share a window).
#[derive(Clone)]
struct SliderDrag(gpui::EntityId);

impl Render for SliderDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

pub struct Slider {
    values: Vec<f32>,
    min: f32,
    max: f32,
    step: f32,
    show_value: bool,
    value_width: Option<f32>,
    format: Format,
    marks: Vec<f32>,
    disabled: bool,
    tone: SliderTone,
    state: Option<ControlState>,
    aria_label: Option<SharedString>,
    /// The thumb a pointer drag moves.
    dragging: Option<usize>,
    /// The root's bounds, recorded each paint (the value ↔ position mapping).
    bounds: Rc<Cell<Bounds<Pixels>>>,
    thumbs: [FocusHandle; 2],
    on_change: Option<ChangeHandler>,
}

impl EventEmitter<SliderEvent> for Slider {}

/// `v` snapped to the step grid from `min`, clamped to `min..=max`, rounded to the step's decimals (no float noise
/// in the readout).
fn snap(v: f32, min: f32, max: f32, step: f32) -> f32 {
    let stepped = if step > 0. { min + ((v - min) / step).round() * step } else { v };
    let decimals = format!("{step}").split_once('.').map_or(0, |(_, fraction)| fraction.len()) as i32;
    let k = 10f32.powi(decimals);
    ((stepped.clamp(min, max)) * k).round() / k
}

impl Slider {
    /// A single slider at 0 on the web defaults: `0..=2`, step 0.1, readout `0.0` format.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Slider {
            values: vec![0.],
            min: 0.,
            max: 2.,
            step: 0.1,
            show_value: true,
            value_width: None,
            format: Rc::new(|v| format!("{v:.1}").into()),
            marks: Vec::new(),
            disabled: false,
            tone: SliderTone::Accent,
            state: None,
            aria_label: None,
            dragging: None,
            bounds: Rc::new(Cell::new(Bounds::default())),
            thumbs: [cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)],
            on_change: None,
        }
    }

    /// The initial values: one for a single slider, two for a range (web `defaultValue`).
    pub fn value(mut self, values: impl Into<Vec<f32>>) -> Self {
        self.values = values.into();
        self.values.truncate(2);
        self
    }

    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        self
    }

    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// The readout beside the track (default on).
    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }

    /// A fixed readout width, so stacked sliders line up (web `valueClassName`, e.g. `w-12`).
    pub fn value_width(mut self, width: f32) -> Self {
        self.value_width = Some(width);
        self
    }

    /// Readout and bubble text (default one decimal).
    pub fn format(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    /// Dots on the track at these values.
    pub fn marks(mut self, marks: impl Into<Vec<f32>>) -> Self {
        self.marks = marks.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn tone(mut self, tone: SliderTone) -> Self {
        self.tone = tone;
        self
    }

    /// Static look for mocks: hover grows the thumb, pressed grows it and shows the bubble, focused shows the bubble
    /// and the focus ring.
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Accessible name (range thumbs add "start" / "end").
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Every user change, with all values.
    pub fn on_change(mut self, handler: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn values(&self) -> &[f32] {
        &self.values
    }

    /// Controlled update: no events.
    pub fn set_value(&mut self, values: impl Into<Vec<f32>>, cx: &mut Context<Self>) {
        let mut values = values.into();
        values.truncate(2);
        if values != self.values {
            self.values = values;
            cx.notify();
        }
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if disabled != self.disabled {
            self.disabled = disabled;
            self.dragging = None;
            cx.notify();
        }
    }

    /// Focuses the first thumb.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.thumbs[0], cx);
    }

    fn fraction(&self, v: f32) -> f32 {
        if self.max > self.min { ((v - self.min) / (self.max - self.min)).clamp(0., 1.) } else { 0. }
    }

    /// The value under window x, from the recorded root bounds (thumb centres span `HALF..width - HALF`).
    fn value_at(&self, x: Pixels) -> f32 {
        let bounds = self.bounds.get();
        let span = f32::from(bounds.size.width) - THUMB;
        let t = if span > 0. { (f32::from(x - bounds.left()) - HALF) / span } else { 0. };
        self.min + t.clamp(0., 1.) * (self.max - self.min)
    }

    /// Moves thumb `i` toward `v` (snapped, kept between its neighbours); reports a change.
    fn set_at(&mut self, i: usize, v: f32, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let lo = if i > 0 { self.values[i - 1] } else { self.min };
        let hi = if i + 1 < self.values.len() { self.values[i + 1] } else { self.max };
        let next = snap(v, self.min, self.max, self.step).clamp(lo, hi);
        if next == self.values[i] {
            return false;
        }
        self.values[i] = next;
        let values = self.values.clone();
        if let Some(handler) = self.on_change.clone() {
            handler(&values, window, cx);
        }
        cx.emit(SliderEvent::Change(values));
        cx.notify();
        true
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let v = self.value_at(event.position.x);
        let mut i = 0;
        for j in 1..self.values.len() {
            let (dj, di) = ((self.values[j] - v).abs(), (self.values[i] - v).abs());
            // Ties (stacked range thumbs) go to the thumb on the side of the press.
            if dj < di || (self.values[j] == self.values[i] && v > self.values[j]) {
                i = j;
            }
        }
        self.dragging = Some(i);
        window.focus(&self.thumbs[i], cx);
        self.set_at(i, v, window, cx);
        cx.notify();
    }

    fn release(&mut self, cx: &mut Context<Self>) {
        if self.dragging.take().is_some() {
            cx.emit(SliderEvent::Commit(self.values.clone()));
            cx.notify();
        }
    }

    fn key(&mut self, i: usize, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let big = if keystroke.modifiers.shift { 10. } else { 1. };
        let v = self.values[i];
        let next = match keystroke.key.as_str() {
            "right" | "up" => v + self.step * big,
            "left" | "down" => v - self.step * big,
            "pageup" => v + self.step * 10.,
            "pagedown" => v - self.step * 10.,
            "home" => self.min,
            "end" => self.max,
            _ => return,
        };
        cx.stop_propagation();
        if self.set_at(i, next, window, cx) {
            cx.emit(SliderEvent::Commit(self.values.clone()));
        }
    }
}

impl Render for Slider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.color;
        let disabled = self.disabled;
        let canvas_color = c.canvas;
        let fade = move |color: Hsla| if disabled { faded_over(color, canvas_color) } else { color };
        let keyboard = window.last_input_was_keyboard();
        let range = self.values.len() > 1;
        let lo = if range { self.fraction(self.values[0]) } else { 0. };
        let hi = self.fraction(*self.values.last().unwrap_or(&self.min));

        let track = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px((ROOT_H - TRACK_H) / 2.))
            .h(px(TRACK_H))
            .rounded_full()
            .bg(fade(c.well))
            .shadow(if disabled { faded_shadows(well_shadows(theme)) } else { well_shadows(theme) });

        let fill = div().absolute().top(px((ROOT_H - TRACK_H) / 2.)).h(px(TRACK_H)).left(relative(lo)).w(relative(hi - lo));
        let fill = match (self.tone, theme.depth.ai.face) {
            (SliderTone::Ai, Paint::Split { split, left, right }) => {
                let halves = Paint::Split {
                    split,
                    left: (fade(left.0), fade(left.1)),
                    right: (fade(right.0), fade(right.1)),
                };
                let (split, left, right) = halves.split_halves().expect("split paint");
                fill.flex()
                    .child(div().h_full().w(relative(split)).rounded_l_full().bg(left))
                    .child(div().h_full().flex_1().rounded_r_full().bg(right))
            }
            _ => fill.rounded_full().bg(fade(c.accent)),
        };

        let mark_color = fade(c.line_strong);
        let marks = self.marks.iter().map(|&m| {
            div()
                .absolute()
                .top(px((ROOT_H - 4.) / 2.))
                .left(relative(self.fraction(m)))
                .ml(px(-2.))
                .size(px(4.))
                .rounded_full()
                .bg(mark_color)
        });

        let ink = theme.depth.ink.face.background().expect("ink fill is vertical");
        let bubble_shadows: Vec<_> = theme.depth.elevation[2].box_shadows().into_iter().filter(|s| !s.inset).collect();
        let (xs, chip, on_ink, focus_ring) = (theme.text.xs, theme.radius.chip, c.on_ink, c.focus_ring);
        let live = !disabled && self.state.is_none();
        let thumbs: Vec<_> = self
            .values
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let handle = &self.thumbs[i];
                let focused = !disabled && handle.is_focused(window);
                let dragged = !disabled && self.dragging == Some(i);
                let grown = dragged || matches!(self.state, Some(ControlState::Pressed | ControlState::Hover));
                let k = if grown { GROW } else { 1. };
                let size = THUMB * k;
                let bubble = (dragged || (focused && keyboard))
                    || matches!(self.state, Some(ControlState::Focused | ControlState::Pressed));
                let ring = (focused && keyboard && self.dragging.is_none()) || self.state == Some(ControlState::Focused);
                let text = (self.format)(v);
                let name = self.aria_label.clone().map(|label| -> SharedString {
                    if range { format!("{label} {}", if i == 0 { "start" } else { "end" }).into() } else { label }
                });
                let bubble = bubble.then(|| {
                    // A zero-width column centred on the thumb: the bubble overflows it evenly.
                    div().absolute().bottom(px(size + 6. * k)).left(px(size / 2.)).w(px(0.)).flex().justify_center().child(
                        div()
                            .flex_none()
                            .px(px(6. * k))
                            .py(px(2. * k))
                            .rounded(px(chip * k))
                            .bg(ink)
                            .shadow(bubble_shadows.clone())
                            .text_size(px(xs.size * k))
                            .line_height(px(xs.line_height * k))
                            .text_color(on_ink)
                            .whitespace_nowrap()
                            .child(text.clone()),
                    )
                });
                let mut thumb = div()
                    .id(("thumb", i))
                    .absolute()
                    .left(px(-size / 2.))
                    .top(px((ROOT_H - size) / 2.))
                    .size(px(size))
                    .rounded_full()
                    .bg(thumb_face(disabled.then_some(canvas_color)))
                    .shadow(thumb_shadows(disabled))
                    .role(Role::Slider)
                    .aria_value(text)
                    .aria_numeric_value(v as f64)
                    .aria_min_numeric_value(self.min as f64)
                    .aria_max_numeric_value(self.max as f64)
                    .when_some(name, |this, name| this.aria_label(name))
                    .children(ring.then(|| interaction::focus_ring(size / 2., focus_ring)))
                    .children(bubble);
                if !disabled {
                    thumb = thumb
                        .track_focus(handle)
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.key(i, event, window, cx)));
                }
                if live && !dragged {
                    let grown = THUMB * GROW;
                    thumb = thumb.hover(move |style| {
                        style.size(px(grown)).left(px(-grown / 2.)).top(px((ROOT_H - grown) / 2.))
                    });
                }
                // A zero-width anchor at the thumb's centre fraction of the rail.
                div().absolute().top_0().h(px(ROOT_H)).w(px(0.)).left(relative(self.fraction(v))).child(thumb)
            })
            .collect();
        let rail = div().absolute().top_0().bottom_0().left(px(HALF)).right(px(HALF)).children(thumbs);

        let bounds = self.bounds.clone();
        let recorder = canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().inset_0();
        let entity = cx.entity_id();
        let mut root = div()
            .id("root")
            .relative()
            .h(px(ROOT_H))
            .flex_1()
            .min_w_0()
            .cursor(if disabled { CursorStyle::OperationNotAllowed } else { CursorStyle::PointingHand })
            .child(recorder)
            .child(track)
            .child(fill)
            .children(marks)
            .child(rail);
        if !disabled {
            let weak = cx.entity().downgrade();
            root = root
                .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
                // GPUI starts the drag on the first move past its threshold and reports drag moves only after that
                // one: the drag constructor gets its offset from the root, so that first move lands too.
                .on_drag(SliderDrag(entity), move |drag, offset, window, cx| {
                    cx.stop_propagation();
                    weak.update(cx, |this, cx| {
                        if let Some(i) = this.dragging {
                            let v = this.value_at(this.bounds.get().left() + offset.x);
                            this.set_at(i, v, window, cx);
                        }
                    })
                    .ok();
                    cx.new(|_| drag.clone())
                })
                .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<SliderDrag>, window, cx| {
                    if event.drag(cx).0 != entity {
                        return;
                    }
                    if let Some(i) = this.dragging {
                        let v = this.value_at(event.event.position.x);
                        this.set_at(i, v, window, cx);
                    }
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.release(cx)))
                .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| this.release(cx)));
        }

        let readout = self.show_value.then(|| {
            let text: Vec<SharedString> = self.values.iter().map(|&v| (self.format)(v)).collect();
            div()
                .flex_none()
                .min_w(px(32.))
                .when_some(self.value_width, |this, width| this.w(px(width)))
                .text_right()
                .font_family(theme.font.mono.clone())
                .text_size(px(theme.text.sm.size))
                .line_height(px(theme.text.sm.line_height))
                .text_color(c.fg_muted)
                .when(disabled, |this| this.opacity(DISABLED))
                .child(SharedString::from(text.join(" – ")))
        });

        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .w_full()
            .min_w(px(160.))
            .text_size(px(theme.text.md.size))
            .line_height(px(theme.text.md.line_height))
            .text_color(c.fg)
            .child(root)
            .children(readout)
    }
}

#[cfg(test)]
mod tests {
    use super::snap;

    #[test]
    fn snap_lands_on_the_step_grid_without_float_noise() {
        assert_eq!(snap(0.73, 0., 2., 0.1), 0.7);
        assert_eq!(snap(2.5, 0., 2., 0.1), 2.);
        assert_eq!(snap(37., 0., 100., 25.), 25.);
        assert_eq!(snap(63., 0., 100., 25.), 75.);
        assert_eq!(snap(-1., 0., 100., 1.), 0.);
    }
}
