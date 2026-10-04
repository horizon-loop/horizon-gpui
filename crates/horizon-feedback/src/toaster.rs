//! Toasts (web `feedback/Toast.tsx`): an app-wide queue ([`toast`] functions, like the web's module store) and the
//! [`Toaster`] view that renders it, newest at the bottom.
//!
//! - The queue lives in an app global ([`ToastStore`]), so `toast::show(..)` works from anywhere; the toaster of each
//!   window renders it. Reusing an id replaces that toast in place (and restarts its clock). Beyond 20 entries the
//!   oldest are dropped; a toaster shows the newest `max` (default 5) and drops the rest.
//! - Auto-dismiss after `duration` (default 5 s; `None` keeps it until dismissed). The clock pauses while the pointer
//!   is over the toast or focus is inside it, and resumes with the time that was left.
//! - Dismissing fades the toast out (`dur-1`) and removes it 160 ms later; new toasts slide up (`dur-3`). Reduced
//!   motion: no slide, no fade, removed at once. Frames run only while one of these plays.

use crate::easing;
use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, ClickEvent, Context, ElementId, Entity, FocusHandle,
    FontWeight, Global, Hsla, InteractiveElement, IntoElement, ParentElement, Render, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Transformation, Window, div, linear_color_stop,
    linear_gradient, percentage, point, prelude::FluentBuilder, px, svg,
};
use horizon_core::infra::anchor::{Align, Placement, Side};
use horizon_core::infra::overlay::{self, Overlay, OverlayId};
use horizon_core::prelude::{Button, ButtonVariant, Icon, IconButton, IconName};
use horizon_core::{ActiveTheme, Size, Tone, motion, surface};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Web `DEFAULT_MS`.
pub const DEFAULT_DURATION: Duration = Duration::from_millis(5000);
/// Web `EXIT_MS`: a dismissed toast is removed this long after it starts fading.
pub const EXIT: Duration = Duration::from_millis(160);
/// Web `STORE_CAP`.
const STORE_CAP: usize = 20;
/// Web `w-[360px]`.
const WIDTH: f32 = 360.;

type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a toast shows. Build with [`ToastOptions::new`], then [`toast::show`].
#[derive(Clone)]
pub struct ToastOptions {
    pub id: Option<SharedString>,
    pub title: SharedString,
    pub description: Option<SharedString>,
    pub tone: Tone,
    pub action: Option<(SharedString, ActionHandler)>,
    /// `None`: until dismissed.
    pub duration: Option<Duration>,
    pub icon: Option<IconName>,
    /// The icon turns (the loading state of [`toast::promise`]).
    pub spinning: bool,
}

impl ToastOptions {
    pub fn new(title: impl Into<SharedString>) -> Self {
        ToastOptions {
            id: None,
            title: title.into(),
            description: None,
            tone: Tone::Neutral,
            action: None,
            duration: Some(DEFAULT_DURATION),
            icon: None,
            spinning: false,
        }
    }

    /// Reusing an id replaces that toast in place.
    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A ghost button under the text.
    pub fn action(mut self, label: impl Into<SharedString>, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.action = Some((label.into(), Rc::new(handler)));
        self
    }

    /// Time before auto-dismiss; `None` keeps the toast until dismissed. Default 5 s.
    pub fn duration(mut self, duration: Option<Duration>) -> Self {
        self.duration = duration;
        self
    }

    /// Replaces the tone glyph.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// One toast in the queue.
pub struct ToastEntry {
    pub options: ToastOptions,
    /// Bumped when the id is reused: the clock restarts and the toast slides in again.
    pub revision: u32,
    pub leaving: bool,
    /// Time left on the clock (`None`: no auto-dismiss).
    remaining: Option<Duration>,
    /// When the running clock started; `None` while paused or without a clock.
    started: Option<Instant>,
    hovered: bool,
    focused: bool,
    timer: Option<Task<()>>,
}

impl ToastEntry {
    pub fn id(&self) -> &SharedString {
        self.options.id.as_ref().expect("stored toasts always have an id")
    }

    /// Whether the auto-dismiss clock is running.
    pub fn clock_running(&self) -> bool {
        self.started.is_some()
    }
}

/// The app-wide toast queue. Read it through [`ToastStore::entity`]; change it through the [`toast`] functions.
pub struct Toasts {
    entries: Vec<ToastEntry>,
    seq: u64,
}

/// App global holding the queue entity.
pub struct ToastStore(Entity<Toasts>);

impl Global for ToastStore {}

impl ToastStore {
    /// The queue, created on first use.
    pub fn entity(cx: &mut App) -> Entity<Toasts> {
        if let Some(store) = cx.try_global::<ToastStore>() {
            return store.0.clone();
        }
        let entity = cx.new(|_| Toasts { entries: Vec::new(), seq: 0 });
        cx.set_global(ToastStore(entity.clone()));
        entity
    }
}

impl Toasts {
    pub fn entries(&self) -> &[ToastEntry] {
        &self.entries
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id().as_ref() == id)
    }

    fn push(&mut self, mut options: ToastOptions, cx: &mut Context<Self>) -> SharedString {
        let id = options.id.clone().unwrap_or_else(|| {
            self.seq += 1;
            SharedString::from(format!("hz-toast-{}", self.seq))
        });
        options.id = Some(id.clone());
        let remaining = options.duration;
        let mut entry = ToastEntry {
            options,
            revision: 0,
            leaving: false,
            remaining,
            started: None,
            hovered: false,
            focused: false,
            timer: None,
        };
        match self.index(&id) {
            Some(i) => {
                let old = &self.entries[i];
                entry.revision = old.revision + 1;
                entry.hovered = old.hovered;
                entry.focused = old.focused;
                self.entries[i] = entry;
                self.start(i, cx);
            }
            None => {
                self.entries.push(entry);
                let last = self.entries.len() - 1;
                self.start(last, cx);
            }
        }
        if self.entries.len() > STORE_CAP {
            let over = self.entries.len() - STORE_CAP;
            self.entries.drain(..over);
        }
        cx.notify();
        id
    }

    /// Starts (or restarts) entry `i`'s clock unless it is paused, leaving, or has none.
    fn start(&mut self, i: usize, cx: &mut Context<Self>) {
        let entry = &mut self.entries[i];
        entry.timer = None;
        entry.started = None;
        let Some(remaining) = entry.remaining else { return };
        if entry.leaving || entry.hovered || entry.focused {
            return;
        }
        entry.started = Some(cx.background_executor().now());
        let id = entry.id().clone();
        let revision = entry.revision;
        entry.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(remaining).await;
            let _ = this.update(cx, |toasts, cx| {
                if toasts.index(&id).is_some_and(|i| toasts.entries[i].revision == revision) {
                    toasts.dismiss(Some(&id), cx);
                }
            });
        }));
    }

    fn pause(&mut self, i: usize, now: Instant) {
        let entry = &mut self.entries[i];
        if let (Some(started), Some(remaining)) = (entry.started.take(), entry.remaining) {
            entry.remaining = Some(remaining.saturating_sub(now.saturating_duration_since(started)));
        }
        entry.timer = None;
    }

    /// Hover / focus changed: pause while either is active, resume when neither is.
    fn set_held(&mut self, id: &str, hovered: Option<bool>, focused: Option<bool>, cx: &mut Context<Self>) {
        let Some(i) = self.index(id) else { return };
        let entry = &mut self.entries[i];
        let was = entry.hovered || entry.focused;
        if let Some(hovered) = hovered {
            entry.hovered = hovered;
        }
        if let Some(focused) = focused {
            entry.focused = focused;
        }
        let held = entry.hovered || entry.focused;
        if held == was || entry.leaving {
            return;
        }
        if held {
            let now = cx.background_executor().now();
            self.pause(i, now);
        } else {
            self.start(i, cx);
        }
        cx.notify();
    }

    fn dismiss(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        let reduced = motion::reduced(cx);
        let mut leaving = Vec::new();
        for entry in &mut self.entries {
            if id.is_none_or(|id| entry.id().as_ref() == id) && !entry.leaving {
                entry.leaving = true;
                entry.timer = None;
                entry.started = None;
                leaving.push((entry.id().clone(), entry.revision));
            }
        }
        if leaving.is_empty() {
            return;
        }
        if reduced {
            self.entries.retain(|entry| !entry.leaving);
        } else {
            for (id, revision) in leaving {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(EXIT).await;
                    let _ = this.update(cx, |toasts, cx| {
                        if let Some(i) = toasts.index(&id)
                            && toasts.entries[i].leaving
                            && toasts.entries[i].revision == revision
                        {
                            toasts.entries.remove(i);
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    /// Drops the oldest entries beyond `max`.
    fn trim(&mut self, max: usize, cx: &mut Context<Self>) {
        if self.entries.len() > max {
            let over = self.entries.len() - max;
            self.entries.drain(..over);
            cx.notify();
        }
    }
}

/// The toast functions (web `toast`, `toast.success`, ..).
pub mod toast {
    use super::*;

    /// Shows a toast; returns its id.
    pub fn show(options: ToastOptions, cx: &mut App) -> SharedString {
        let store = ToastStore::entity(cx);
        store.update(cx, |toasts, cx| toasts.push(options, cx))
    }

    pub fn success(title: impl Into<SharedString>, cx: &mut App) -> SharedString {
        show(ToastOptions::new(title).tone(Tone::Success), cx)
    }

    pub fn error(title: impl Into<SharedString>, cx: &mut App) -> SharedString {
        show(ToastOptions::new(title).tone(Tone::Danger), cx)
    }

    pub fn ai(title: impl Into<SharedString>, cx: &mut App) -> SharedString {
        show(ToastOptions::new(title).tone(Tone::Ai), cx)
    }

    /// Dismisses one toast (fades out, then removed).
    pub fn dismiss(id: &str, cx: &mut App) {
        let store = ToastStore::entity(cx);
        store.update(cx, |toasts, cx| toasts.dismiss(Some(id), cx));
    }

    pub fn dismiss_all(cx: &mut App) {
        let store = ToastStore::entity(cx);
        store.update(cx, |toasts, cx| toasts.dismiss(None, cx));
    }

    /// Shows `loading` (spinning, no auto-dismiss) until `future` settles, then swaps to `success` or `error` in
    /// place. A toast dismissed while loading stays dismissed. Returns the future's result.
    pub fn promise<T: 'static, E: 'static>(
        future: impl Future<Output = Result<T, E>> + 'static,
        loading: impl Into<SharedString>,
        success: impl Into<SharedString>,
        error: impl Into<SharedString>,
        cx: &mut App,
    ) -> Task<Result<T, E>> {
        let mut options = ToastOptions::new(loading).icon(IconName::Refresh).duration(None);
        options.spinning = true;
        let id = show(options, cx);
        let (success, error) = (success.into(), error.into());
        cx.spawn(async move |cx| {
            let result = future.await;
            let _ = cx.update(|cx| {
                let store = ToastStore::entity(cx);
                let alive = store.read(cx).index(&id).is_some_and(|i| !store.read(cx).entries[i].leaving);
                if alive {
                    let (title, tone) = match &result {
                        Ok(_) => (success, Tone::Success),
                        Err(_) => (error, Tone::Danger),
                    };
                    show(ToastOptions::new(title).id(id).tone(tone), cx);
                }
            });
            result
        })
    }
}

/// Where the stack sits in the window (web `position`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToasterPosition {
    #[default]
    BottomRight,
    TopRight,
    BottomLeft,
    TopCenter,
}

/// One toast's card: `bg-raised rounded-card shadow-hz-3 p-3`, 360px. Shared by the live stack and static demos.
#[derive(IntoElement)]
pub struct ToastCard {
    id: ElementId,
    options: ToastOptions,
    on_dismiss: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
}

impl ToastCard {
    pub fn new(id: impl Into<ElementId>, options: ToastOptions) -> Self {
        ToastCard { id: id.into(), options, on_dismiss: None }
    }

    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
}

/// The spinning glyph of a loading toast.
struct SpinIcon {
    icon: IconName,
    color: Hsla,
}

impl Render for SpinIcon {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let glyph = svg().path(self.icon.path()).size(px(16.)).flex_none().text_color(self.color);
        if motion::reduced(cx) {
            return glyph.into_any_element();
        }
        glyph
            .with_animation("hz-spin", Animation::new(Duration::from_millis(800)).repeat(), |glyph, t| {
                glyph.with_transformation(Transformation::rotate(percentage(t)))
            })
            .into_any_element()
    }
}

impl RenderOnce for ToastCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ToastCard { id, options, on_dismiss } = self;
        let selector = options.id.clone().unwrap_or_default();
        let tone = options.tone;
        let glyph_color = {
            let colors = tone.colors(cx.theme());
            if tone == Tone::Ai { colors.hue } else { colors.fg }
        };
        let icon_name = options.icon.unwrap_or(tone.icon());
        let icon: AnyElement = if options.spinning {
            let style = gpui::StyleRefinement::default().size(px(16.)).flex_none();
            motion::isolated(
                (id.clone(), "hz-toast-spin"),
                style,
                window,
                cx,
                |_| SpinIcon { icon: icon_name, color: glyph_color },
                |view: &mut SpinIcon| {
                    let changed = view.icon != icon_name || view.color != glyph_color;
                    view.icon = icon_name;
                    view.color = glyph_color;
                    changed
                },
            )
        } else {
            Icon::new(icon_name).size(px(16.)).color(glyph_color).into_any_element()
        };

        let theme = cx.theme();
        let c = &theme.color;
        let (md, base) = (theme.text.md, theme.text.base);
        let depth = theme.depth.elevation_on(3, theme.oklch.raised);
        let ai_stripe = (tone == Tone::Ai).then(|| {
            div().absolute().top_0().bottom_0().left_0().w(px(2.)).bg(linear_gradient(
                180.,
                linear_color_stop(c.ai_1, 0.),
                linear_color_stop(c.ai_3, 1.),
            )
            .color_space(gpui::ColorSpace::Oklab))
        });
        let action = options.action.map(|(label, handler)| {
            Button::new((id.clone(), "hz-toast-action"), label)
                .variant(ButtonVariant::Ghost)
                .size(Size::Sm)
                .on_click(move |_, window, cx| handler(window, cx))
        });
        let dismiss = IconButton::new((id.clone(), "hz-toast-dismiss"), IconName::Close)
            .label("Dismiss notification")
            .size(Size::Sm)
            .when_some(on_dismiss, |button, handler| {
                button.on_click(move |_: &ClickEvent, window, cx| handler(window, cx))
            });

        surface::surface(depth, theme.radius.card)
            .flex()
            .items_start()
            .gap(px(12.))
            .w(px(WIDTH))
            .p(px(12.))
            .overflow_hidden()
            .text_color(c.fg)
            .children(ai_stripe)
            .child(div().flex().flex_none().mt(px(2.)).child(icon))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(md.size))
                            .line_height(px(md.line_height))
                            .font_weight(FontWeight::MEDIUM)
                            .child(options.title),
                    )
                    .when_some(options.description, |this, description| {
                        this.child(
                            div()
                                .mt(px(2.))
                                .text_size(px(base.size))
                                .line_height(px(base.line_height))
                                .text_color(c.fg_muted)
                                .child(description),
                        )
                    })
                    .when_some(action, |this, action| this.child(div().ml(px(-10.)).mt(px(6.)).child(action))),
            )
            .child(
                div()
                    .flex_none()
                    .mr(px(-4.))
                    .mt(px(-4.))
                    .debug_selector(|| format!("hz-toast-dismiss-{selector}"))
                    .child(dismiss),
            )
    }
}

/// Per-toast view state of a toaster: the focus handle that tracks "focus inside" and its listeners.
struct Held {
    focus: FocusHandle,
    _subscriptions: [Subscription; 2],
}

/// Renders the toast queue as a column (newest at the bottom), 8px apart. One per window; place it with the
/// window's overlay host (`horizon_core::infra::overlay`) or in a fixed corner of the window content.
pub struct Toaster {
    store: Entity<Toasts>,
    position: ToasterPosition,
    max: usize,
    held: HashMap<SharedString, Held>,
    _observe: Subscription,
}

impl Toaster {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = ToastStore::entity(cx);
        let observe = cx.observe(&store, |this: &mut Toaster, store, cx| {
            store.update(cx, |toasts, cx| toasts.trim(this.max, cx));
            let live: Vec<SharedString> = store.read(cx).entries.iter().map(|e| e.id().clone()).collect();
            this.held.retain(|id, _| live.contains(id));
            cx.notify();
        });
        Toaster { store, position: ToasterPosition::BottomRight, max: 5, held: HashMap::new(), _observe: observe }
    }

    pub fn position(mut self, position: ToasterPosition) -> Self {
        self.position = position;
        self
    }

    /// Visible toasts; older ones are dropped. Default 5.
    pub fn max(mut self, max: usize) -> Self {
        self.max = max.max(1);
        self
    }

    pub fn current_position(&self) -> ToasterPosition {
        self.position
    }

    /// Opens `toaster` on the window's overlay host, 16px from the window corner of its position: a layer that
    /// takes no focus and is never closed by outside presses or Escape. Open it before other overlays (at window
    /// setup, or from an event handler); returns the layer id (`None` without an overlay host).
    pub fn mount(toaster: Entity<Toaster>, window: &mut Window, cx: &mut App) -> Option<OverlayId> {
        let viewport = window.viewport_size();
        let (w, h) = (f32::from(viewport.width), f32::from(viewport.height));
        let (at, side, align) = match toaster.read(cx).position {
            ToasterPosition::BottomRight => ((w - 16., h - 16.), Side::Top, Align::End),
            ToasterPosition::TopRight => ((w - 16., 16.), Side::Bottom, Align::End),
            ToasterPosition::BottomLeft => ((16., h - 16.), Side::Top, Align::Start),
            ToasterPosition::TopCenter => ((w / 2., 16.), Side::Bottom, Align::Center),
        };
        let placement = Placement { side, align, offset: 0., align_offset: 0., margin: 16. };
        overlay::open(
            Overlay::at(point(px(at.0), px(at.1)), toaster)
                .placement(placement)
                .take_focus(false)
                .close_on_outside_press(false)
                .close_on_escape(false),
            window,
            cx,
        )
    }

    fn held(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) -> FocusHandle {
        if let Some(held) = self.held.get(id) {
            return held.focus.clone();
        }
        let focus = cx.focus_handle();
        let (in_id, out_id) = (id.clone(), id.clone());
        let focus_in = cx.on_focus_in(&focus, window, move |this, _, cx| {
            this.store.update(cx, |toasts, cx| toasts.set_held(&in_id, None, Some(true), cx));
        });
        let focus_out = cx.on_focus_out(&focus, window, move |this, _, _, cx| {
            this.store.update(cx, |toasts, cx| toasts.set_held(&out_id, None, Some(false), cx));
        });
        self.held.insert(id.clone(), Held { focus: focus.clone(), _subscriptions: [focus_in, focus_out] });
        focus
    }
}

impl Render for Toaster {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reduced = motion::reduced(cx);
        let entries: Vec<(SharedString, ToastOptions, u32, bool)> = {
            let toasts = self.store.read(cx);
            let skip = toasts.entries.len().saturating_sub(self.max);
            toasts.entries[skip..].iter().map(|e| (e.id().clone(), e.options.clone(), e.revision, e.leaving)).collect()
        };
        let enter = Duration::from_secs_f32(cx.theme().duration.d3);
        let exit = Duration::from_secs_f32(cx.theme().duration.d1);
        let cards: Vec<AnyElement> = entries
            .into_iter()
            .map(|(id, options, revision, leaving)| {
                let focus = self.held(&id, window, cx);
                let store = self.store.downgrade();
                let hover_store = self.store.downgrade();
                let (dismiss_id, hover_id) = (id.clone(), id.clone());
                let card = ToastCard::new(ElementId::Name(id.clone()), options).on_dismiss(move |_, cx| {
                    let _ = store.update(cx, |toasts, cx| toasts.dismiss(Some(&dismiss_id), cx));
                });
                let selector = id.clone();
                let wrapper = div()
                    .id(ElementId::NamedInteger(id.clone(), revision as u64))
                    .debug_selector(move || format!("hz-toast-{selector}"))
                    .track_focus(&focus)
                    .on_hover(move |hovered, _, cx| {
                        let hovered = *hovered;
                        let _ =
                            hover_store.update(cx, |toasts, cx| toasts.set_held(&hover_id, Some(hovered), None, cx));
                    })
                    .child(card);
                match (reduced, leaving) {
                    (true, _) => wrapper.into_any_element(),
                    (false, true) => wrapper
                        .with_animation(
                            ElementId::NamedInteger(SharedString::from(format!("{id}-out")), revision as u64),
                            Animation::new(exit).with_easing(easing::hz_ease_out),
                            |this, t| this.opacity(1. - t),
                        )
                        .into_any_element(),
                    (false, false) => wrapper
                        .with_animation(
                            ElementId::NamedInteger(SharedString::from(format!("{id}-in")), revision as u64),
                            Animation::new(enter).with_easing(easing::hz_ease_out),
                            |this, t| this.opacity(t).mt(px(6. * (1. - t))).mb(px(-6. * (1. - t))),
                        )
                        .into_any_element(),
                }
            })
            .collect();
        let align_end = matches!(self.position, ToasterPosition::BottomRight | ToasterPosition::TopRight);
        let center = self.position == ToasterPosition::TopCenter;
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .map(|d| {
                if center {
                    d.items_center()
                } else if align_end {
                    d.items_end()
                } else {
                    d.items_start()
                }
            })
            .children(cards)
    }
}
