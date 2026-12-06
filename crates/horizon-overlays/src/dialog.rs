//! `Dialog` and `Sheet` (web `overlays/Dialog.tsx`, `overlays/Sheet.tsx` on Radix Dialog; GPUIX `overlays/Dialog.tsx`,
//! `Sheet.tsx`): a modal panel on the core overlay host, which owns the scrim, the focus trap (Tab cycles inside),
//! Escape and scrim-press dismissal and focus return.
//!
//! ```text
//!   panel (bg dialog, shadow-hz-4, rounded-hz-window; dialog: centred, 400/520/680/880 px, max 85vh;
//!          sheet: against an edge, full height (420 px) or full width (max 85vh))
//!     header   p-5 pb-3: title (lg semibold) + description (md muted) … close (ghost sm icon button)
//!     body     px-5 pb-5, scrolls
//!     footer   bg panel, p-4, gap-2, right-aligned, 1px line on top (hz-hairline-t)
//! ```
//!
//! Same overlay pattern as core's `Popover`: the open overlay's id lives in keyed element state, the panel is a small
//! entity rendered by the host, controlled / default open applies after the frame (`window.defer`). Body and footer
//! are builders run every frame the panel renders, handed a [`DialogHandle`] so footer buttons can close it (web
//! `Dialog.Close asChild`).
//!
//! Entry motion (web `hz-overlay-motion` / `hz-slide-*`): the dialog fades in and settles 6px over `dur-2`, a sheet
//! slides in from its edge over `dur-3`; frames only while it moves, none with reduced motion.

use horizon_core::sp;
use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, Context, Corners, ElementId, Entity, FocusHandle,
    InteractiveElement, IntoElement, ParentElement, Render, RenderOnce, SharedString, StatefulInteractiveElement, Styled,
    Window, div, prelude::FluentBuilder, px,
};
use horizon_core::infra::overlay::{self, Overlay, OverlayId};
use horizon_core::motion;
use horizon_core::prelude::*;
use std::rc::Rc;
use std::time::Duration;

type Builder = Rc<dyn Fn(&DialogHandle, &mut Window, &mut App) -> AnyElement>;
type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Dialog width (web `size`): 400 / 520 / 680 / 880 px.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DialogSize {
    Sm,
    #[default]
    Md,
    Lg,
    Xl,
}

impl DialogSize {
    pub fn width(self) -> f32 {
        match self {
            DialogSize::Sm => 400.,
            DialogSize::Md => 520.,
            DialogSize::Lg => 680.,
            DialogSize::Xl => 880.,
        }
    }
}

/// The edge a [`Sheet`] slides in from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SheetSide {
    #[default]
    Right,
    Left,
    Bottom,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Dialog(DialogSize),
    Sheet(SheetSide, f32),
}

/// What the panel shows; swapped in place while open so live builders stay current.
#[derive(Clone)]
struct Config {
    kind: Kind,
    title: Option<SharedString>,
    description: Option<SharedString>,
    body: Option<Builder>,
    footer: Option<Builder>,
    dismissible: bool,
    initial_focus: Option<FocusHandle>,
    on_open_change: Option<OpenChange>,
}

#[derive(Default)]
struct ShellState {
    overlay: Option<OverlayId>,
    panel: Option<Entity<DialogPanel>>,
    initialized: bool,
}

/// Opens and closes one dialog or sheet; handed to triggers (`trigger_with`) and to the body and footer builders.
#[derive(Clone)]
pub struct DialogHandle {
    state: Entity<ShellState>,
    config: Rc<Config>,
}

impl DialogHandle {
    pub fn is_open(&self, window: &Window, cx: &App) -> bool {
        self.state.read(cx).overlay.is_some_and(|id| overlay::is_open(id, window, cx))
    }

    pub fn open(&self, window: &mut Window, cx: &mut App) {
        if self.is_open(window, cx) {
            return;
        }
        let config = self.config.clone();
        let panel = cx.new(|_| DialogPanel { config: config.clone(), handle: None, generation: 0 });
        let state = self.state.downgrade();
        let on_open_change = config.on_open_change.clone();
        let placement = match config.kind {
            Kind::Dialog(_) => ModalPlacement::Center,
            Kind::Sheet(SheetSide::Right, _) => ModalPlacement::Right,
            Kind::Sheet(SheetSide::Left, _) => ModalPlacement::Left,
            Kind::Sheet(SheetSide::Bottom, _) => ModalPlacement::Bottom,
        };
        let mut layer = Overlay::modal(panel.clone())
            .modal_placement(placement)
            .close_on_escape(config.dismissible)
            .close_on_outside_press(config.dismissible)
            .on_close(move |_, window, cx| {
                let _ = state.update(cx, |state, cx| {
                    state.overlay = None;
                    state.panel = None;
                    cx.notify();
                });
                if let Some(listener) = &on_open_change {
                    listener(false, window, cx);
                }
            });
        if let Some(focus) = &config.initial_focus {
            layer = layer.focus(focus);
        }
        let id = overlay::open(layer, window, cx);
        let handle = self.clone();
        panel.update(cx, |panel, _| {
            panel.handle = Some(handle);
            panel.generation = id.map_or(0, hash_id);
        });
        self.state.update(cx, |state, cx| {
            state.overlay = id;
            state.panel = id.map(|_| panel);
            cx.notify();
        });
        if id.is_some()
            && let Some(listener) = &config.on_open_change
        {
            listener(true, window, cx);
        }
    }

    pub fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(id) = self.state.read(cx).overlay {
            overlay::close(id, window, cx);
        }
    }

    pub fn toggle(&self, window: &mut Window, cx: &mut App) {
        if self.is_open(window, cx) {
            self.close(window, cx);
        } else {
            self.open(window, cx);
        }
    }

    fn set_open(&self, open: bool, window: &mut Window, cx: &mut App) {
        if open {
            self.open(window, cx);
        } else {
            self.close(window, cx);
        }
    }
}

fn hash_id(id: OverlayId) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish()
}

/// The panel view the overlay host renders.
struct DialogPanel {
    config: Rc<Config>,
    handle: Option<DialogHandle>,
    /// Keys the entry animation to this opening.
    generation: u64,
}

impl Render for DialogPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(handle) = self.handle.clone() else { return div().into_any_element() };
        let config = self.config.clone();
        let reduced = motion::reduced(cx);
        let viewport = window.viewport_size();
        let theme = cx.theme();
        let (fg, muted, line) = (theme.color.fg, theme.color.fg_muted, theme.color.line);
        // `shadow-hz-4` on `dialog` and a `panel` footer, or their glass with panel glass on.
        let (depth, footer_fill, glass) = (theme.panels.dialog.clone(), theme.panels.dialog_footer, theme.panels.glass);
        let radius_px = theme.radius.window;
        let radius = px(radius_px);
        let (md, lg) = (theme.text.md, theme.text.lg);
        let (d2, d3) = (theme.duration.d2, theme.duration.d3);
        let max_h = viewport.height * 0.85;

        let header = div()
            .flex()
            .flex_row()
            .flex_none()
            .items_start()
            .gap(sp(12.))
            .px(sp(20.))
            .pt(sp(20.))
            .pb(sp(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .when_some(config.title.clone(), |this, title| {
                        this.child(Text::new(title).size(TextSize::Lg).weight(gpui::FontWeight::SEMIBOLD).color(fg))
                    })
                    .when_some(config.description.clone(), |this, description| {
                        this.child(div().mt(sp(4.)).child(Text::new(description).size(TextSize::Md).color(muted)))
                    }),
            )
            .when(config.dismissible, |this| {
                let handle = handle.clone();
                this.child(
                    IconButton::new("hz-dialog-close", IconName::Close)
                        .label("Close")
                        .variant(ButtonVariant::Ghost)
                        .size(Size::Sm)
                        .on_click(move |_, window, cx| handle.close(window, cx)),
                )
            });

        let body = div()
            .id("hz-dialog-body")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(sp(20.))
            .pb(sp(20.))
            .text_size(px(md.size))
            .line_height(px(md.line_height))
            .children(config.body.as_ref().map(|build| build(&handle, window, cx)));

        let kind = config.kind;
        let footer = config.footer.as_ref().map(|build| {
            div()
                .relative()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .justify_end()
                .gap(sp(8.))
                .p(sp(16.))
                .bg(footer_fill)
                .map(|this| match kind {
                    Kind::Dialog(_) => this.rounded_b(radius),
                    Kind::Sheet(SheetSide::Right, _) => this.rounded_bl(radius),
                    Kind::Sheet(SheetSide::Left, _) => this.rounded_br(radius),
                    Kind::Sheet(SheetSide::Bottom, _) => this,
                })
                .child(div().absolute().top_0().left_0().right_0().h(px(1.)).bg(line))
                .child(build(&handle, window, cx))
        });

        let base = div()
            .id("hz-dialog")
            .debug_selector(|| "hz-dialog".into())
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_color(fg)
            .text_size(px(lg.size))
            .map(|this| match kind {
                Kind::Dialog(size) => this.w(px(size.width()).min(viewport.width - px(32.))).max_h(max_h),
                Kind::Sheet(SheetSide::Right | SheetSide::Left, width) => this.w(px(width).min(viewport.width)).h(viewport.height),
                Kind::Sheet(SheetSide::Bottom, _) => this.w(viewport.width).max_h(max_h),
            })
            .child(header)
            .child(body)
            .children(footer);
        let all = Corners { top_left: true, top_right: true, bottom_right: true, bottom_left: true };
        let corners = match kind {
            Kind::Dialog(_) => all,
            Kind::Sheet(SheetSide::Right, _) => Corners { top_right: false, bottom_right: false, ..all },
            Kind::Sheet(SheetSide::Left, _) => Corners { top_left: false, bottom_left: false, ..all },
            Kind::Sheet(SheetSide::Bottom, _) => Corners { bottom_left: false, bottom_right: false, ..all },
        };
        let panel = Surface::on(base, depth, radius_px).corners(corners).panel(true);

        if reduced {
            return panel.into_any_element();
        }
        let id = ElementId::from(("hz-dialog-enter", self.generation));
        let travel = match kind {
            Kind::Sheet(SheetSide::Bottom, _) => f32::from(max_h),
            Kind::Sheet(_, width) => width.min(f32::from(viewport.width)),
            Kind::Dialog(_) => 0.,
        };
        let enter = Enter { kind, id, dialog: d2, sheet: d3, travel };
        // A glass panel paints its drops beside the surface (`Surface::panel`): they move and fade with it in a box
        // around both.
        if glass { enter.animate(div().flex().flex_col().child(panel)) } else { enter.animate(panel) }
    }
}

/// The entry motion (module docs): a dialog fades in and settles 6px over `dialog` s, a sheet slides `travel` px in
/// from its edge over `sheet` s.
struct Enter {
    kind: Kind,
    id: ElementId,
    dialog: f32,
    sheet: f32,
    travel: f32,
}

impl Enter {
    fn animate<E: Styled + IntoElement + 'static>(self, element: E) -> AnyElement {
        let ease = |t: f32| 1. - (1. - t).powi(3);
        let Enter { kind, id, dialog, sheet, travel } = self;
        match kind {
            Kind::Dialog(_) => element
                .with_animation(id, Animation::new(Duration::from_secs_f32(dialog)).with_easing(ease), |this, t| {
                    this.opacity(t).top(px(6. * (1. - t)))
                })
                .into_any_element(),
            Kind::Sheet(side, _) => element
                .with_animation(id, Animation::new(Duration::from_secs_f32(sheet)).with_easing(ease), move |this, t| {
                    let offset = px(travel * (1. - t));
                    match side {
                        SheetSide::Right => this.left(offset),
                        SheetSide::Left => this.left(-offset),
                        SheetSide::Bottom => this.top(offset),
                    }
                })
                .into_any_element(),
        }
    }
}

enum Trigger {
    Element(AnyElement),
    With(Box<dyn FnOnce(DialogHandle) -> AnyElement>),
}

/// The shared builder state of [`Dialog`] and [`Sheet`].
struct Shell {
    id: ElementId,
    trigger: Option<Trigger>,
    config: Config,
    open: Option<bool>,
    default_open: bool,
}

impl Shell {
    fn new(id: ElementId, kind: Kind) -> Self {
        Shell {
            id,
            trigger: None,
            config: Config {
                kind,
                title: None,
                description: None,
                body: None,
                footer: None,
                dismissible: true,
                initial_focus: None,
                on_open_change: None,
            },
            open: None,
            default_open: false,
        }
    }

    fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let state = window.use_keyed_state((self.id.clone(), "hz-dialog"), cx, |_, _| ShellState::default());
        let config = Rc::new(self.config);
        // Keep an open panel's builders current; no notify (the host re-renders it with the frame).
        if let Some(panel) = state.read(cx).panel.clone() {
            panel.update(cx, |panel, _| panel.config = config.clone());
        }
        let handle = DialogHandle { state: state.clone(), config };

        let first = !state.read(cx).initialized;
        let wanted = self.open.or((first && self.default_open).then_some(true));
        if first {
            state.update(cx, |state, _| state.initialized = true);
        }
        let is_open = state.read(cx).overlay.is_some();
        if let Some(open) = wanted.filter(|&open| open != is_open) {
            let handle = handle.clone();
            window.defer(cx, move |window, cx| handle.set_open(open, window, cx));
        }

        match self.trigger {
            Some(Trigger::Element(element)) => div()
                .id(self.id)
                .flex()
                .flex_none()
                .on_click(move |_, window, cx| handle.open(window, cx))
                .child(element)
                .into_any_element(),
            Some(Trigger::With(build)) => div().id(self.id).flex().flex_none().child(build(handle)).into_any_element(),
            None => div().into_any_element(),
        }
    }
}

macro_rules! shell_builders {
    ($ty:ident) => {
        impl $ty {
            /// A trigger opened by a click on it (pointer only; prefer [`Self::trigger_with`] for controls).
            pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
                self.shell.trigger = Some(Trigger::Element(trigger.into_any_element()));
                self
            }

            /// A trigger built around the handle: `.trigger_with(|dialog| Button::new(..).on_click(move |_, w, cx|
            /// dialog.open(w, cx)))`, so keyboard activation works.
            pub fn trigger_with<E: IntoElement>(mut self, build: impl FnOnce(DialogHandle) -> E + 'static) -> Self {
                self.shell.trigger = Some(Trigger::With(Box::new(move |handle| build(handle).into_any_element())));
                self
            }

            pub fn title(mut self, title: impl Into<SharedString>) -> Self {
                self.shell.config.title = Some(title.into());
                self
            }

            pub fn description(mut self, description: impl Into<SharedString>) -> Self {
                self.shell.config.description = Some(description.into());
                self
            }

            /// The scrolling body, rebuilt every frame the panel renders (read entities in it for live data).
            pub fn body<E: IntoElement>(
                mut self,
                build: impl Fn(&DialogHandle, &mut Window, &mut App) -> E + 'static,
            ) -> Self {
                self.shell.config.body = Some(Rc::new(move |handle, window, cx| build(handle, window, cx).into_any_element()));
                self
            }

            /// The footer bar's content (right-aligned buttons); close from a button with `handle.close(..)`.
            pub fn footer<E: IntoElement>(
                mut self,
                build: impl Fn(&DialogHandle, &mut Window, &mut App) -> E + 'static,
            ) -> Self {
                self.shell.config.footer = Some(Rc::new(move |handle, window, cx| build(handle, window, cx).into_any_element()));
                self
            }

            /// Close button, Escape and a scrim press close it. Default true.
            pub fn dismissible(mut self, dismissible: bool) -> Self {
                self.shell.config.dismissible = dismissible;
                self
            }

            /// What takes focus on open (web: the first field). Default: the panel.
            pub fn initial_focus(mut self, handle: &FocusHandle) -> Self {
                self.shell.config.initial_focus = Some(handle.clone());
                self
            }

            /// Controlled open state; pair with `on_open_change`.
            pub fn open(mut self, open: bool) -> Self {
                self.shell.open = Some(open);
                self
            }

            pub fn default_open(mut self, open: bool) -> Self {
                self.shell.default_open = open;
                self
            }

            /// Runs after it opened (`true`) or closed (`false`) for any reason.
            pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
                self.shell.config.on_open_change = Some(Rc::new(listener));
                self
            }
        }

        impl RenderOnce for $ty {
            fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
                self.shell.render(window, cx)
            }
        }
    };
}

/// Modal dialog with a scrim, header, body and footer bar (see the module docs).
///
/// ```ignore
/// Dialog::new("rename")
///     .title("Rename file")
///     .description("Update references in 4 files.")
///     .initial_focus(&name_field.focus_handle(cx))
///     .body(move |_, _, _| name_field.clone())
///     .footer(|dialog, _, _| {
///         let (cancel, ok) = (dialog.clone(), dialog.clone());
///         inline(2)
///             .child(Button::new("cancel", "Cancel").variant(ButtonVariant::Ghost).on_click(move |_, w, cx| cancel.close(w, cx)))
///             .child(Button::new("ok", "Rename").variant(ButtonVariant::Primary).on_click(move |_, w, cx| ok.close(w, cx)))
///     })
///     .trigger_with(|dialog| Button::new("open", "Rename…").on_click(move |_, w, cx| dialog.open(w, cx)))
/// ```
#[derive(IntoElement)]
pub struct Dialog {
    shell: Shell,
}

impl Dialog {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Dialog { shell: Shell::new(id.into(), Kind::Dialog(DialogSize::Md)) }
    }

    pub fn size(mut self, size: DialogSize) -> Self {
        self.shell.config.kind = Kind::Dialog(size);
        self
    }
}

shell_builders!(Dialog);

/// Modal panel that slides in from an edge: the same shell as [`Dialog`], against the right (default), left or
/// bottom edge.
#[derive(IntoElement)]
pub struct Sheet {
    shell: Shell,
}

impl Sheet {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Sheet { shell: Shell::new(id.into(), Kind::Sheet(SheetSide::Right, 420.)) }
    }

    pub fn side(mut self, side: SheetSide) -> Self {
        if let Kind::Sheet(slot, _) = &mut self.shell.config.kind {
            *slot = side;
        }
        self
    }

    /// Panel width in px for left and right sheets. Default 420.
    pub fn width(mut self, width: f32) -> Self {
        if let Kind::Sheet(_, slot) = &mut self.shell.config.kind {
            *slot = width;
        }
        self
    }
}

shell_builders!(Sheet);
