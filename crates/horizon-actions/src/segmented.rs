//! `SegmentedControl` (web `actions/SegmentedControl.tsx` on Radix `ToggleGroup type="single"`; GPUIX
//! `actions/SegmentedControl.tsx`): exclusive choice in a pill well; a raised keycap slides to the selection.
//!
//! Web look: track `hz-well rounded-full p-[3px]`; items `h-5 px-2.5 text-xs` / `h-6 px-3 text-sm` /
//! `h-[30px] px-4 text-base`, icons 12/14/16, `gap-1.5 font-medium rounded-full`, the selected one `fg`, the others
//! `fg-muted` (hover `fg`). The indicator is `bg-hz-key shadow-hz-key rounded-full` under the selected item; it
//! glides (`left`, `width`) over `dur-3` (260 ms) `ease-out` when the selection changes, never on the first paint.
//! Static `state`: hover tints the indicator, pressed paints it `shadow-hz-key-down` over the key face, focused rings
//! the selected item. Disabled fades the indicator and the items (never the track).
//!
//! Item geometry is computed from shaped label widths, so the indicator box is known while rendering (no measuring
//! pass). The indicator is an isolated cached view: its glide frames re-render only it, and nothing requests frames
//! once it rests (none at all under reduced motion).
//!
//! Keyboard (Radix roving focus): the control is one tab stop, the selected item; arrows move focus between enabled
//! items (wrapping), Home/End to the ends; Enter or Space selects the focused item.

use horizon_core::sp;
use crate::roving::Roving;
use gpui::{
    Animation, AnimationExt, App, BoxShadow, Context, CursorStyle, ElementId, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Pixels, Render, RenderOnce, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, point, prelude::FluentBuilder, px,
};
use horizon_core::color::{BLACK, alpha, parse};
use horizon_core::components::text::exact_line_with;
use horizon_core::components::{Icon, IconName};
use horizon_core::depth::{Depth, Paint};
use horizon_core::interaction::ControlState;
use horizon_core::{ActiveTheme, Size, Surface, ThemeName, motion};
use smallvec::SmallVec;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Track padding (web `p-[3px]`).
const PAD: f32 = 3.;
/// Icon to label (web `gap-1.5`).
const GAP: f32 = 6.;

#[derive(Clone, Debug, PartialEq)]
pub struct SegmentedOption {
    pub value: SharedString,
    pub label: SharedString,
    pub icon: Option<IconName>,
    pub disabled: bool,
}

impl SegmentedOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        SegmentedOption { value: value.into(), label: label.into(), icon: None, disabled: false }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

type ValueChange = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    options: SmallVec<[SegmentedOption; 4]>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    on_value_change: Option<ValueChange>,
    size: Size,
    disabled: bool,
    state: Option<ControlState>,
    aria_label: Option<SharedString>,
}

impl SegmentedControl {
    pub fn new(id: impl Into<ElementId>, options: impl IntoIterator<Item = SegmentedOption>) -> Self {
        SegmentedControl {
            id: id.into(),
            options: options.into_iter().collect(),
            value: None,
            default_value: None,
            on_value_change: None,
            size: Size::Md,
            disabled: false,
            state: None,
            aria_label: None,
        }
    }

    /// Controlled selection; report changes with `on_value_change` and pass the new value back.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Uncontrolled initial selection (default: the first option).
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    /// The newly selected value (never the current one again).
    pub fn on_value_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(listener));
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Static look (mocks, docs): hover and pressed act on the sliding key, focused rings the selected item.
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
}

/// Per-size metrics (web `ITEM`).
struct Metrics {
    height: f32,
    pad: f32,
    text: horizon_core::tokens::TextStep,
    icon: f32,
}

fn metrics(size: Size, cx: &App) -> Metrics {
    let t = &cx.theme().text;
    match size {
        Size::Sm => Metrics { height: 20., pad: 10., text: t.xs, icon: 12. },
        Size::Md => Metrics { height: 24., pad: 12., text: t.sm, icon: 14. },
        Size::Lg => Metrics { height: 30., pad: 16., text: t.base, icon: 16. },
    }
}

/// The shaped advance width of `text` in the theme's sans at `size`, medium weight (what `exact_line_with` lays out).
fn label_width(text: &SharedString, size: f32, window: &mut Window, cx: &App) -> Pixels {
    let mut style = window.text_style();
    style.font_family = cx.theme().font.sans.clone();
    style.font_weight = FontWeight::MEDIUM;
    let run = style.to_run(text.len());
    window.text_system().shape_line(text.clone(), px(size), &[run], None).width
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let SegmentedControl { id, options, value, default_value, on_value_change, size, disabled, state, aria_label } =
            self;
        let m = metrics(size, cx);
        let own = value.is_none().then(|| {
            let initial = default_value.clone().or_else(|| options.first().map(|o| o.value.clone())).unwrap_or_default();
            window.use_keyed_state(ElementId::from((id.clone(), "hz-value")), cx, move |_, _| initial)
        });
        let current: SharedString = value.unwrap_or_else(|| own.as_ref().map(|own| own.read(cx).clone()).unwrap_or_default());

        // Geometry: each item's width from its shaped label.
        let widths: SmallVec<[f32; 4]> = options
            .iter()
            .map(|o| {
                let text: f32 = label_width(&o.label, m.text.size, window, cx).into();
                2. * m.pad + text + o.icon.map_or(0., |_| m.icon + GAP)
            })
            .collect();
        let selected = options.iter().position(|o| o.value == current);
        let indicator_box = selected.map(|at| (PAD + widths[..at].iter().sum::<f32>(), widths[at]));

        let enabled = !disabled;
        let stops: SmallVec<[usize; 4]> =
            options.iter().enumerate().filter(|(_, o)| enabled && !o.disabled).map(|(at, _)| at).collect();
        let roving = Roving::new(
            &id,
            stops.iter().map(|&at| ElementId::from((id.clone(), options[at].value.clone()))),
            selected.and_then(|sel| stops.iter().position(|&at| at == sel)),
            window,
            cx,
        );

        let indicator = indicator_box.map(|(left, width)| {
            let look = IndicatorLook {
                height: m.height,
                faded: disabled,
                hover: state == Some(ControlState::Hover),
                pressed: state == Some(ControlState::Pressed),
            };
            let target = Target { left, width };
            motion::isolated(
                ElementId::from((id.clone(), "hz-indicator")),
                StyleRefinement::default().absolute().inset_0(),
                window,
                cx,
                |_| Indicator { look, shown: target, from: target, started: None, generation: 0 },
                |view: &mut Indicator| view.update(look, target),
            )
        });

        let items: SmallVec<[gpui::AnyElement; 4]> = options
            .into_iter()
            .enumerate()
            .map(|(at, option)| {
                let is_selected = Some(at) == selected;
                let item_disabled = disabled || option.disabled;
                let stop = stops.iter().position(|&s| s == at);
                let handle = stop.map(|stop| roving.handle(stop));
                let focus_visible = handle.as_ref().is_some_and(|h| h.is_focused(window) && window.last_input_was_keyboard());
                let label = exact_line_with(option.label.clone(), m.text.size, None, Some(FontWeight::MEDIUM), window)
                    .debug_selector(|| format!("hz-segmented-label:{}", option.value));
                let theme = cx.theme();
                let c = &theme.color;
                let ring = focus_visible || (state == Some(ControlState::Focused) && is_selected);
                let hover_fg = c.fg;
                let select = {
                    let value = option.value.clone();
                    let own = own.clone();
                    let on_change = on_value_change.clone();
                    move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        if is_selected {
                            return;
                        }
                        if let Some(own) = &own {
                            own.update(cx, |current, cx| {
                                *current = value.clone();
                                cx.notify();
                            });
                        }
                        if let Some(listener) = &on_change {
                            listener(&value, window, cx);
                        }
                    }
                };
                div()
                    .id(ElementId::from((id.clone(), option.value.clone())))
                    .debug_selector(|| format!("hz-segmented-item:{}", option.value))
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .gap(sp(GAP))
                    .h(px(m.height))
                    .w(px(widths[at]))
                    .rounded_full()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(m.text.size))
                    .line_height(px(m.text.line_height))
                    .text_color(if is_selected { c.fg } else { c.fg_muted })
                    .aria_label(option.label)
                    .when(!is_selected && !item_disabled, |this| this.hover(move |s| s.text_color(hover_fg)))
                    .when(item_disabled, |this| this.opacity(0.45).cursor(CursorStyle::OperationNotAllowed))
                    .when_some(handle, |this, handle| this.track_focus(&handle))
                    .when(!item_disabled, |this| this.on_click(select))
                    .children(option.icon.map(|icon| Icon::new(icon).size(px(m.icon))))
                    .child(label)
                    .when(ring, |this| this.child(horizon_core::interaction::focus_ring(m.height / 2., c.focus_ring)))
                    .into_any_element()
            })
            .collect();

        let theme = cx.theme();
        let height = m.height + 2. * PAD;
        let track = div()
            .id(id.clone())
            .debug_selector(|| "hz-segmented".into())
            .flex()
            .flex_none()
            .items_center()
            .p(sp(PAD))
            .when_some(aria_label, |this, label| this.aria_label(label))
            .on_key_down(roving.on_key_down());
        Surface::on(track, theme.depth.well.clone(), height / 2.).height(height).children(indicator).children(items)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct IndicatorLook {
    height: f32,
    faded: bool,
    hover: bool,
    pressed: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct Target {
    left: f32,
    width: f32,
}

/// The sliding keycap: rests at `shown`, or glides from `from` to `shown` while `started` is recent.
struct Indicator {
    look: IndicatorLook,
    shown: Target,
    from: Target,
    started: Option<Instant>,
    generation: usize,
}

/// `--hz-dur-3`.
const SLIDE: Duration = Duration::from_millis(260);

impl Indicator {
    /// New props; returns whether to re-render. A moved target glides from where the indicator is now.
    fn update(&mut self, look: IndicatorLook, target: Target) -> bool {
        let changed_look = self.look != look;
        self.look = look;
        if target == self.shown {
            return changed_look;
        }
        let now = Instant::now();
        self.from = self.current(now);
        self.shown = target;
        self.started = Some(now);
        self.generation += 1;
        true
    }

    /// Where the indicator is at `now`.
    fn current(&self, now: Instant) -> Target {
        match self.started {
            Some(started) if now - started < SLIDE => {
                let t = ease_out((now - started).as_secs_f32() / SLIDE.as_secs_f32());
                lerp(self.from, self.shown, t)
            }
            _ => self.shown,
        }
    }
}

fn lerp(a: Target, b: Target, t: f32) -> Target {
    Target { left: a.left + (b.left - a.left) * t, width: a.width + (b.width - a.width) * t }
}

/// `--hz-ease-out: cubic-bezier(0.23, 1, 0.32, 1)`: solve x(s) = t by Newton steps, return y(s).
pub(crate) fn ease_out(t: f32) -> f32 {
    cubic_bezier(0.23, 1., 0.32, 1., t)
}

fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0. {
        return 0.;
    }
    if t >= 1. {
        return 1.;
    }
    let curve = |a: f32, b: f32, s: f32| {
        let u = 1. - s;
        3. * u * u * s * a + 3. * u * s * s * b + s * s * s
    };
    let slope = |a: f32, b: f32, s: f32| {
        let u = 1. - s;
        3. * u * u * a + 6. * u * s * (b - a) + 3. * s * s * (1. - b)
    };
    let mut s = t;
    for _ in 0..8 {
        let dx = curve(x1, x2, s) - t;
        let d = slope(x1, x2, s);
        if dx.abs() < 1e-5 || d.abs() < 1e-6 {
            break;
        }
        s = (s - dx / d).clamp(0., 1.);
    }
    curve(y1, y2, s)
}

impl Render for Indicator {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let IndicatorLook { height, faded, hover, pressed } = self.look;
        let radius = height / 2.;
        let depth = if pressed { pressed_depth(theme) } else { theme.depth.key.clone() };
        let key = Surface::on(div(), depth, radius)
            .height(height)
            .size_full()
            .overlay((hover && !pressed).then_some(theme.color.hover))
            .faded(faded.then_some(0.45));
        let slot = div().absolute().top(px(PAD)).h(px(height));
        let (from, to) = (self.from, self.shown);
        let animating = self.started.is_some_and(|started| started.elapsed() < SLIDE) && !motion::reduced(cx);
        let frame = div().size_full().relative();
        if animating {
            frame.child(
                slot.child(key).with_animation(
                    ("hz-slide", self.generation),
                    Animation::new(SLIDE).with_easing(ease_out),
                    move |slot, t| {
                        let at = lerp(from, to, t);
                        slot.left(px(at.left)).w(px(at.width))
                    },
                ),
            )
        } else {
            frame.child(slot.left(px(to.left)).w(px(to.width)).child(key))
        }
    }
}

/// Web pressed indicator: `bg-hz-key` (the key gradient) under `shadow-hz-key-down`
/// (`inset 0 1px 3px shade/.16, inset 0 0 0 1px shade/.08`; dark `4px black/.6`, ring `black/.5`).
fn pressed_depth(theme: &horizon_core::Theme) -> Depth {
    let light = theme.name == ThemeName::Light;
    let shade = if light { parse("oklch(23% 0.01 264)").expect("static token") } else { BLACK };
    let key = &theme.depth.key;
    let (top, bottom) = match key.face {
        Paint::Vertical { top, bottom, .. } => (top, bottom),
        Paint::Solid(color) => (color, color),
        Paint::Split { .. } => (theme.color.key_top, theme.color.key_bot),
    };
    Depth {
        ring: alpha(shade, if light { 0.08 } else { 0.5 }).to_hsla(),
        ring_inset: true,
        edge_top: top,
        edge_bottom: bottom,
        face: key.face,
        inset: None,
        shadow: Some(BoxShadow {
            color: alpha(shade, if light { 0.16 } else { 0.6 }).to_hsla(),
            offset: point(px(0.), px(1.)),
            blur_radius: px(if light { 3. } else { 4. }),
            spread_radius: px(0.),
            inset: true,
        }),
        tight: None,
    }
}
