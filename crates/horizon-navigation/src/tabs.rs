//! `Tabs` and `TabPanel` (web `overlays/Tabs.tsx`; GPUIX `overlays/Tabs.tsx`): tabbed navigation with a sliding
//! indicator, each item paired with a panel of the same value.
//!
//! Look (web `TRIGGER` / `LIST` / `INDICATOR`): triggers `gap-1.5 font-medium`, 14px icons, an optional [`Counter`],
//! active `fg`, inactive `fg-muted` → `fg` on hover, disabled 45%. `Pill` (default): the list is a `hz-well rounded-full
//! p-[3px] gap-0.5` (self-start) and the indicator a raised keycap (`bg-hz-key shadow-hz-key`); triggers `h-7 px-3
//! text-hz-base` (`sm`: `h-6 px-2.5 text-hz-sm`), `rounded-full`. `Underline`: the list sits on a hairline (`gap-1`,
//! items at the bottom) and the indicator is a 2px `fg` bar at the bottom; triggers `h-9 px-3` (`sm`: `h-8 px-2.5`).
//! Closable tabs (`pr-1.5`) get a 16px round close button after the trigger (not a tab stop).
//!
//! The indicator glides (`left`/`width`, 260 ms `--hz-ease-out`) to the active trigger: trigger bounds are recorded
//! during prepaint (no notify unless they changed), and the indicator itself is an isolated cached view
//! ([`horizon_core::motion::isolated`]) that requests frames only while gliding; it jumps on first placement and under
//! reduced motion. The active panel fades in (`hz-animate-fade-in`, `dur-2`) when the selection changes.
//!
//! Keys (Radix tabs, automatic activation): only the active tab is a tab stop; Left/Right move to the previous/next
//! enabled tab (wrapping) and select it, Home/End the first/last; Delete or Backspace on a closable tab calls
//! `on_close`. Value: controlled (`value` + `on_value_change`) or uncontrolled (`default_value`, else the first item).

use horizon_core::sp;
use crate::motion::{Transition, animate, ease_out};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, Context, ElementId, FocusHandle, FontWeight, IntoElement,
    KeyDownEvent, ParentElement, Pixels, Refineable, Render, RenderOnce, SharedString, StyleRefinement, Styled, Window,
    div, prelude::*, px,
};
use horizon_core::components::text::exact_line_with;
use horizon_core::components::{Icon, IconName};
use horizon_core::{ActiveTheme, Surface, interaction, motion};
use horizon_data::Counter;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// One tab.
#[derive(Clone)]
pub struct TabItem {
    value: SharedString,
    label: SharedString,
    icon: Option<IconName>,
    count: Option<u64>,
    disabled: bool,
    closable: bool,
}

impl TabItem {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        TabItem { value: value.into(), label: label.into(), icon: None, count: None, disabled: false, closable: false }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A [`Counter`] after the label.
    pub fn count(mut self, count: u64) -> Self {
        self.count = Some(count);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A close button after the trigger; Delete / Backspace on the focused tab close it too.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabsVariant {
    /// A well with a sliding keycap.
    #[default]
    Pill,
    /// Dense chrome with a sliding ink bar.
    Underline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabsSize {
    Sm,
    #[default]
    Md,
}

type ValueHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

/// Content for one tab (web `TabPanel`). Inside [`Tabs`] (via [`Tabs::panel`]) only the active one renders and it
/// fades in when selected; on its own it renders as a plain panel.
#[derive(IntoElement)]
pub struct TabPanel {
    value: SharedString,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl TabPanel {
    pub fn new(value: impl Into<SharedString>) -> Self {
        TabPanel { value: value.into(), children: Vec::new(), style: StyleRefinement::default() }
    }

    fn base(style: &StyleRefinement, cx: &App) -> gpui::Div {
        let theme = cx.theme();
        let md = theme.text.md;
        let mut base = div()
            .rounded(px(theme.radius.control))
            .text_size(px(md.size))
            .line_height(px(md.line_height))
            .text_color(theme.color.fg_muted);
        base.style().refine(style);
        base
    }
}

impl ParentElement for TabPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for TabPanel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TabPanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        TabPanel::base(&self.style, cx).children(self.children)
    }
}

#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    items: Vec<TabItem>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    on_value_change: Option<ValueHandler>,
    on_close: Option<ValueHandler>,
    variant: TabsVariant,
    size: TabsSize,
    panels: Vec<TabPanel>,
    aria_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Tabs {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Tabs {
            id: id.into(),
            items: Vec::new(),
            value: None,
            default_value: None,
            on_value_change: None,
            on_close: None,
            variant: TabsVariant::Pill,
            size: TabsSize::Md,
            panels: Vec::new(),
            aria_label: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = TabItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Controlled selected value; pair with [`Tabs::on_value_change`].
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Initially selected value when uncontrolled (default: the first item).
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    pub fn on_value_change(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    /// Called with a closable tab's value when its close button, Delete or Backspace is pressed.
    pub fn on_close(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    pub fn variant(mut self, variant: TabsVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: TabsSize) -> Self {
        self.size = size;
        self
    }

    /// The panel for one value; only the active one renders.
    pub fn panel(mut self, panel: TabPanel) -> Self {
        self.panels.push(panel);
        self
    }

    pub fn panels(mut self, panels: impl IntoIterator<Item = TabPanel>) -> Self {
        self.panels.extend(panels);
        self
    }

    /// Accessible name of the tab list.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
}

impl Styled for Tabs {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The enabled tab Left / Right (`"left"`, `"right"`, wrapping) moves to from `from`, or the first / last enabled one
/// for `"home"` / `"end"`.
pub fn next_enabled(disabled: &[bool], from: usize, key: &str) -> Option<usize> {
    let n = disabled.len();
    if n == 0 {
        return None;
    }
    let enabled = |i: &usize| !disabled[*i];
    match key {
        "home" => (0..n).find(enabled),
        "end" => (0..n).rev().find(enabled),
        "right" => (1..=n).map(|d| (from + d) % n).find(enabled),
        "left" => (1..=n).map(|d| (from + n - d) % n).find(enabled),
        _ => None,
    }
}

/// Retained per-Tabs state: the uncontrolled value, the last shown value (for the panel fade) and the trigger boxes
/// relative to the list, recorded during prepaint.
struct TabsState {
    value: Option<SharedString>,
    shown: Option<SharedString>,
    changed: bool,
    boxes: Vec<Bounds<Pixels>>,
}

/// The indicator's target box relative to the list, and the value it marks.
#[derive(Clone, Copy, PartialEq)]
struct IndicatorBox {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

struct Indicator {
    variant: TabsVariant,
    target: Option<IndicatorBox>,
    active: Option<SharedString>,
    left: Transition,
    width: Transition,
    top: Transition,
    height: Transition,
}

impl Indicator {
    fn new(variant: TabsVariant) -> Self {
        Indicator {
            variant,
            target: None,
            active: None,
            left: Transition::settled(0.),
            width: Transition::settled(0.),
            top: Transition::settled(0.),
            height: Transition::settled(0.),
        }
    }

    /// Moves to `target`: glides when the active tab changed since the last placement (and motion is on), jumps
    /// otherwise (first placement, layout changes). Returns whether anything changed.
    fn retarget(&mut self, variant: TabsVariant, target: Option<IndicatorBox>, active: &SharedString, glide: bool, seconds: f32) -> bool {
        if self.variant == variant && self.target == target && self.active.as_ref() == Some(active) {
            return false;
        }
        let animate = glide && self.target.is_some() && self.active.as_ref().is_some_and(|a| a != active);
        if let Some(t) = target {
            let now = Instant::now();
            self.left.set(t.left, seconds, animate, now);
            self.width.set(t.width, seconds, animate, now);
            self.top.set(t.top, seconds, animate, now);
            self.height.set(t.height, seconds, animate, now);
        }
        self.variant = variant;
        self.target = target;
        self.active = Some(active.clone());
        true
    }
}

impl Render for Indicator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layer = div().size_full();
        if self.target.is_none() {
            return layer;
        }
        let now = Instant::now();
        let (left, width) = (self.left.progress(window, now), self.width.progress(window, now));
        let (top, height) = (self.top.progress(window, now), self.height.progress(window, now));
        let theme = cx.theme();
        match self.variant {
            TabsVariant::Pill => layer.child(
                div().absolute().left(px(left)).top(px(top)).w(px(width)).h(px(height)).child(
                    Surface::on(div().size_full(), theme.depth.key.clone(), height / 2.).height(height),
                ),
            ),
            TabsVariant::Underline => layer.child(
                div().absolute().left(px(left)).bottom_0().w(px(width)).h(px(2.)).rounded_full().bg(theme.color.fg),
            ),
        }
    }
}

fn part(id: &ElementId, name: impl Into<SharedString>) -> ElementId {
    (id.clone(), name.into()).into()
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Tabs { id, items, value, default_value, on_value_change, on_close, variant, size, panels, aria_label, style } = self;
        let state = window.use_keyed_state(part(&id, "tabs"), cx, |_, _| TabsState {
            value: None,
            shown: None,
            changed: false,
            boxes: Vec::new(),
        });
        let controlled = value.is_some();
        let fallback = || default_value.clone().or_else(|| items.first().map(|i| i.value.clone())).unwrap_or_default();
        let current: SharedString = value.clone().or_else(|| state.read(cx).value.clone()).unwrap_or_else(fallback);
        let active_index = items.iter().position(|i| i.value == current);
        let animate = animate(cx);
        let fade = state.update(cx, |s, _| {
            if s.shown.as_ref().is_some_and(|shown| *shown != current) {
                s.changed = true;
            }
            s.shown = Some(current.clone());
            s.changed && animate
        });

        // Selecting: uncontrolled updates the state; the owner hears every change.
        let select: Rc<dyn Fn(&SharedString, &mut Window, &mut App)> = Rc::new({
            let (state, current) = (state.clone(), current.clone());
            move |next, window, cx| {
                if *next == current {
                    return;
                }
                if !controlled {
                    let next = next.clone();
                    state.update(cx, |s, cx| {
                        s.value = Some(next);
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_value_change {
                    handler(next, window, cx);
                }
            }
        });

        let foci: Vec<Option<interaction::Focus>> = items
            .iter()
            .map(|item| (!item.disabled).then(|| interaction::focus(&part(&id, item.value.clone()), window, cx)))
            .collect();
        let handles: Vec<Option<FocusHandle>> = foci.iter().map(|f| f.as_ref().map(|f| f.handle.clone())).collect();

        let theme = cx.theme();
        let (pill, sm) = (variant == TabsVariant::Pill, size == TabsSize::Sm);
        let height = match (variant, size) {
            (TabsVariant::Pill, TabsSize::Sm) => 24.,
            (TabsVariant::Pill, TabsSize::Md) => 28.,
            (TabsVariant::Underline, TabsSize::Sm) => 32.,
            (TabsVariant::Underline, TabsSize::Md) => 36.,
        };
        let pad = if sm { 10. } else { 12. };
        let text = if sm { theme.text.sm } else { theme.text.base };
        let radius = if pill { height / 2. } else { theme.radius.chip };
        let d3 = theme.duration.d3;
        let d2 = theme.duration.d2;

        // Indicator target from the boxes recorded last frame.
        let target = active_index.and_then(|i| state.read(cx).boxes.get(i).copied()).map(|b| IndicatorBox {
            left: b.origin.x / px(1.),
            top: b.origin.y / px(1.),
            width: b.size.width / px(1.),
            height: b.size.height / px(1.),
        });
        let indicator = motion::isolated(
            part(&id, "indicator"),
            StyleRefinement::default().absolute().inset_0(),
            window,
            cx,
            |_| Indicator::new(variant),
            |view: &mut Indicator| view.retarget(variant, target, &current, animate, d3),
        );

        // Labels at their exact advance (the indicator matches the web's fractional trigger widths).
        let labels: Vec<AnyElement> = items
            .iter()
            .map(|item| exact_line_with(item.label.clone(), text.size, None, Some(FontWeight::MEDIUM), window).into_any_element())
            .collect();

        let theme = cx.theme();
        let c = theme.color;
        let boxes: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>> = Rc::new(RefCell::new(vec![None; items.len()]));
        let closable_values: Vec<Option<SharedString>> =
            items.iter().map(|i| i.closable.then(|| i.value.clone())).collect();
        let values: Vec<SharedString> = items.iter().map(|i| i.value.clone()).collect();
        let disabled: Rc<[bool]> = items.iter().map(|i| i.disabled).collect();

        let triggers = items.into_iter().zip(foci).zip(labels).enumerate().map(|(index, ((item, focus), label))| {
            let active = item.value == current;
            let TabItem { value, icon, count, disabled, closable, .. } = item;
            let (fg, muted) = (c.fg, c.fg_muted);
            let trigger = div()
                .id(part(&id, value.clone()))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(sp(6.))
                .h(px(height))
                .pl(sp(pad))
                .pr(sp(if closable { 6. } else { pad }))
                .rounded(px(radius))
                .whitespace_nowrap()
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(text.size))
                .line_height(px(text.line_height))
                .text_color(if active { fg } else { muted })
                .when(!active && !disabled, |this| this.hover(move |s| s.text_color(fg)))
                .when(disabled, |this| this.opacity(0.45).cursor_not_allowed())
                .when(!disabled, |this| this.cursor_pointer())
                .children(icon.map(|icon| Icon::new(icon).size(sp(14.))))
                .child(label)
                .children(count.map(Counter::new));
            let trigger = match focus {
                Some(focus) => {
                    let (select, value) = (select.clone(), value.clone());
                    trigger
                        .track_focus(&focus.handle.clone().tab_stop(active))
                        .on_click(move |_, window, cx| select(&value, window, cx))
                        .when(focus.visible, |this| this.child(interaction::focus_ring(radius, c.focus_ring)))
                }
                None => trigger,
            };
            let close = closable.then(|| {
                let (on_close, value) = (on_close.clone(), value.clone());
                let (hover, fg_hover) = (c.hover_2, c.fg);
                div()
                    .id(part(&id, format!("close-{value}")))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(sp(16.))
                    // web: -ml-1 — pulls the close button into the closable trigger's pr-1.5
                    .ml(sp(-4.))
                    .mr(sp(4.))
                    .rounded_full()
                    .text_color(c.fg_subtle)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover).text_color(fg_hover))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        if let Some(handler) = &on_close {
                            handler(&value, window, cx);
                        }
                    })
                    .child(Icon::new(IconName::Close).size(sp(12.)))
            });
            let boxes = boxes.clone();
            div()
                .flex()
                .flex_none()
                .items_center()
                .on_children_prepainted(move |bounds, _, _| {
                    if let Some(first) = bounds.first() {
                        boxes.borrow_mut()[index] = Some(*first);
                    }
                })
                .child(trigger)
                .children(close)
        }).collect::<Vec<_>>();

        // The list: [indicator layer, triggers..]; its prepaint turns trigger bounds into boxes relative to the
        // layer (the list's own box) and re-renders only when they changed.
        let record = {
            let state = state.clone();
            move |bounds: Vec<Bounds<Pixels>>, _: &mut Window, cx: &mut App| {
                let Some(origin) = bounds.first().map(|b| b.origin) else { return };
                let next: Vec<Bounds<Pixels>> = boxes
                    .borrow()
                    .iter()
                    .map(|b| b.map(|b| Bounds { origin: b.origin - origin, size: b.size }).unwrap_or_default())
                    .collect();
                if state.read(cx).boxes != next {
                    state.update(cx, |s, cx| {
                        s.boxes = next;
                        cx.notify();
                    });
                }
            }
        };
        let keys = {
            let select = select.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(from) = handles.iter().position(|h| h.as_ref().is_some_and(|h| h.is_focused(window))) else {
                    return;
                };
                let key = event.keystroke.key.as_str();
                if key == "delete" || key == "backspace" {
                    if let (Some(value), Some(handler)) = (&closable_values[from], &on_close) {
                        handler(value, window, cx);
                        cx.stop_propagation();
                    }
                    return;
                }
                let Some(to) = next_enabled(&disabled, from, key) else { return };
                cx.stop_propagation();
                if let Some(handle) = &handles[to] {
                    window.focus(handle, cx);
                }
                select(&values[to], window, cx);
            }
        };

        let list = div()
            .on_children_prepainted(record)
            .id(part(&id, "list"))
            .relative()
            .flex()
            .when(pill, |this| this.items_center().gap(sp(2.)))
            .when(!pill, |this| this.items_end().gap(sp(4.)))
            .when_some(aria_label, |this, label| this.aria_label(label))
            .on_key_down(keys)
            .child(indicator)
            .children(triggers);
        let list = if pill {
            let edge = height + 6.;
            // web: p-[3px]
            Surface::on(div().flex().flex_none().self_start().p(sp(3.)), theme.depth.well.clone(), edge / 2.)
                .height(edge)
                .child(list)
                .into_any_element()
        } else {
            div()
                .relative()
                .child(div().absolute().left_0().right_0().bottom_0().h(px(1.)).bg(c.line))
                .child(list)
                .into_any_element()
        };

        // Every panel takes a slot in the column (Radix renders inactive panels as empty, hidden-content boxes, so
        // each adds a gap on the web too); only the active one has content.
        let panels = panels.into_iter().map(|panel| {
            if panel.value != current {
                return div().into_any_element();
            }
            let body = TabPanel::base(&panel.style, cx).children(panel.children);
            if fade {
                body.with_animation(
                    part(&id, format!("fade-{current}")),
                    Animation::new(Duration::from_secs_f32(d2)).with_easing(ease_out),
                    |body, t| body.opacity(t),
                )
                .into_any_element()
            } else {
                body.into_any_element()
            }
        });

        let mut root = div().flex().flex_col().gap(sp(12.));
        root.style().refine(&style);
        root.child(list).children(panels)
    }
}
