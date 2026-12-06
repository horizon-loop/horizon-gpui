//! `AppFrame` (web `shell/AppFrame.tsx`; GPUIX `shell/AppFrame.tsx`): the whole-window IDE shell: title bar, dock
//! bars, floating tool-window panels on the canvas with 6px gaps, the editor and the status bar.
//!
//! Web: `flex min-w-0 flex-col overflow-hidden rounded-hz-window bg-hz-canvas shadow-hz-4`, never shorter than 480px;
//! the middle row `flex min-h-0 flex-1 gap-1.5 px-1.5`: the left dock bar, three nested bare `SplitPane`s (left panel
//! 280px `200..=480`; right panel 380px `280..=640`; bottom panel 220px `120..=480` under the editor), the right dock
//! bar. Panels are `flex min-h-0 min-w-0 flex-col overflow-hidden rounded-hz-card shadow-hz-1`, `bg-hz-panel` (the
//! editor `bg-hz-surface`); a closed panel's slot collapses and its content is not rendered.
//!
//! The default dock bars drive the panels: left "Files" toggles the left panel, left "Console" / "Issues" the bottom
//! panel ([`BottomTool`] says which shows pressed and which `bottom_tool_panel` renders; pressing the other one while
//! open switches the tool), right "Apollo" the right panel; every press is also reported through
//! `on_tool_window_press`. Hiding a panel ([`FrameSlot::hide`], e.g. a `DockPanel`'s Hide button) returns focus to its
//! stripe button when focus was inside it. F6 / Shift+F6 move focus between the regions (title bar, stripes, panels,
//! editor, status bar). Not ported: the web's animated slide of opening and closing panels (a layout animation would
//! re-lay out the frame every frame).
//!
//! Performance: every slot is a view (any `Entity`; [`FramePane`] wraps a render closure) embedded `.cached(..)` at
//! the size the frame gives it. A frame render (a split drag step, a panel toggle) re-renders only the slots whose size
//! changed; the title bar, the status bar, the dock bars and unchanged panels reuse their last frame. Hover inside a
//! slot repaints only that slot's view.
//!
//! Value flow (the `TextField` pattern): the entity holds sizes, open states and the bottom tool; `default_*` / the
//! sizing builders seed them, `set_*` change them without an echo, user changes go to the `on_*` listeners.

use horizon_core::sp;
use crate::dock_bar::{DockBar, DockSide, StripeItem};
use crate::status_bar::StatusBar;
use crate::title_bar::TitleBar;
use gpui::{
    AnyElement, AnyView, App, AppContext, Context, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, SharedString, StyleRefinement, Styled, WeakEntity, Window, div, prelude::*,
};
use horizon_core::components::{IconName, Orientation, SplitPane, SplitSide};
use horizon_core::{ActiveTheme, Surface};
use std::rc::Rc;

/// A docked panel slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PanelSlot {
    Left,
    Right,
    Bottom,
}

/// Which bottom tool the left dock bar shows pressed (web `BottomTool`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BottomTool {
    #[default]
    Console,
    Issues,
}

impl BottomTool {
    pub fn id(self) -> &'static str {
        match self {
            BottomTool::Console => "console",
            BottomTool::Issues => "issues",
        }
    }
}

/// A handle a panel uses to hide its own slot (web `useFramePanel().hide`).
#[derive(Clone)]
pub struct FrameSlot {
    frame: WeakEntity<AppFrame>,
    slot: PanelSlot,
}

impl FrameSlot {
    /// Collapses the slot; focus inside it moves to its stripe button first.
    pub fn hide(&self, window: &mut Window, cx: &mut App) {
        let slot = self.slot;
        let _ = self.frame.update(cx, |frame, cx| frame.hide(slot, window, cx));
    }
}

/// A view that renders a closure: wrap stateless slot content so the frame can cache it.
pub struct FramePane {
    render: Box<dyn Fn(&mut Window, &mut App) -> AnyElement>,
}

impl FramePane {
    pub fn new<E: IntoElement>(render: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        FramePane { render: Box::new(move |window, cx| render(window, cx).into_any_element()) }
    }
}

impl Render for FramePane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.render)(window, cx)
    }
}

/// The default dock bars, each its own cached view: a frame render (a drag step) does not rebuild them.
struct Stripe {
    side: DockSide,
    pressed: Vec<SharedString>,
    frame: WeakEntity<AppFrame>,
    focus: Vec<(SharedString, FocusHandle)>,
    badges: Vec<(SharedString, u64)>,
}

fn left_items() -> (Vec<StripeItem>, Vec<StripeItem>) {
    (
        vec![
            StripeItem::new("files", "Files", IconName::FolderTree),
            StripeItem::new("history", "History", IconName::GitCommit),
            StripeItem::new("outline", "Outline", IconName::Tree),
        ],
        vec![StripeItem::new("console", "Console", IconName::Terminal), StripeItem::new("issues", "Issues", IconName::Warning)],
    )
}

fn right_items() -> (Vec<StripeItem>, Vec<StripeItem>) {
    (
        vec![
            StripeItem::new("apollo", "Apollo", IconName::Sparkles),
            StripeItem::new("database", "Database", IconName::Database),
            StripeItem::new("build", "Build", IconName::Build),
        ],
        vec![StripeItem::new("notifications", "Notifications", IconName::Bell)],
    )
}

impl Render for Stripe {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (top, bottom) = if self.side == DockSide::Left { left_items() } else { right_items() };
        let badge = |item: StripeItem| match self.badges.iter().find(|(id, _)| *id == item.id) {
            Some((_, count)) => item.badge(*count),
            None => item,
        };
        let (top, bottom): (Vec<_>, Vec<_>) = (top.into_iter().map(badge).collect(), bottom.into_iter().map(badge).collect());
        let frame = self.frame.clone();
        let side = self.side;
        let mut bar = DockBar::new(if side == DockSide::Left { "hz-frame-left-stripe" } else { "hz-frame-right-stripe" })
            .side(side)
            .top(top)
            .bottom(bottom)
            .pressed(self.pressed.clone())
            .on_press(move |id, next, window, cx| {
                let _ = frame.update(cx, |frame, cx| frame.press(side, id, next, window, cx));
            })
            .h_full();
        for (id, handle) in &self.focus {
            bar = bar.focus_handle(id.clone(), handle.clone());
        }
        bar
    }
}

type SizeListener = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type OpenListener = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type ToolListener = Rc<dyn Fn(BottomTool, &mut Window, &mut App)>;
type PressListener = Rc<dyn Fn(DockSide, &SharedString, bool, &mut Window, &mut App)>;

/// Regions F6 cycles through, in order.
const REGIONS: usize = 8;
const R_TITLE: usize = 0;
const R_LEFT_STRIPE: usize = 1;
const R_LEFT: usize = 2;
const R_EDITOR: usize = 3;
const R_BOTTOM: usize = 4;
const R_RIGHT: usize = 5;
const R_RIGHT_STRIPE: usize = 6;
const R_STATUS: usize = 7;
const REGION_NAMES: [&str; REGIONS] =
    ["titlebar", "left-stripe", "left", "editor", "bottom", "right", "right-stripe", "status"];

pub struct AppFrame {
    id: ElementId,
    title_bar: AnyView,
    status_bar: AnyView,
    left_stripe: AnyView,
    right_stripe: AnyView,
    default_stripes: Option<(Entity<Stripe>, Entity<Stripe>)>,
    left: Option<AnyView>,
    right: Option<AnyView>,
    bottom: Option<AnyView>,
    bottom_tools: [Option<AnyView>; 2],
    editor: Option<AnyView>,
    left_width: f32,
    right_width: f32,
    bottom_height: f32,
    left_open: bool,
    right_open: Option<bool>,
    bottom_open: Option<bool>,
    bottom_tool: BottomTool,
    regions: [FocusHandle; REGIONS],
    stripe_focus: Vec<(SharedString, FocusHandle)>,
    on_left_width_change: Option<SizeListener>,
    on_right_width_change: Option<SizeListener>,
    on_bottom_height_change: Option<SizeListener>,
    on_left_open_change: Option<OpenListener>,
    on_right_open_change: Option<OpenListener>,
    on_bottom_open_change: Option<OpenListener>,
    on_bottom_tool_change: Option<ToolListener>,
    on_tool_window_press: Option<PressListener>,
}

impl AppFrame {
    /// An empty frame: a bare title bar and status bar, the default dock bars, the left panel slot open (it shows
    /// once `left` is given). Add slots with the builders.
    pub fn new(id: impl Into<ElementId>, cx: &mut Context<Self>) -> Self {
        let title_bar: AnyView = cx.new(|_| FramePane::new(|_, _| TitleBar::new("hz-frame-title"))).into();
        let status_bar: AnyView = cx.new(|_| FramePane::new(|_, _| StatusBar::new("hz-frame-status"))).into();
        let stripe_focus: Vec<(SharedString, FocusHandle)> = ["files", "console", "issues", "apollo"]
            .into_iter()
            .map(|id| (SharedString::from(id), cx.focus_handle()))
            .collect();
        let frame = cx.entity().downgrade();
        let left = cx.new(|_| Stripe {
            side: DockSide::Left,
            pressed: Vec::new(),
            frame: frame.clone(),
            focus: stripe_focus.iter().filter(|(id, _)| id != "apollo").cloned().collect(),
            badges: Vec::new(),
        });
        let right = cx.new(|_| Stripe {
            side: DockSide::Right,
            pressed: Vec::new(),
            frame,
            focus: stripe_focus.iter().filter(|(id, _)| id == "apollo").cloned().collect(),
            badges: Vec::new(),
        });
        let mut this = AppFrame {
            id: id.into(),
            title_bar,
            status_bar,
            left_stripe: left.clone().into(),
            right_stripe: right.clone().into(),
            default_stripes: Some((left, right)),
            left: None,
            right: None,
            bottom: None,
            bottom_tools: [None, None],
            editor: None,
            left_width: 280.,
            right_width: 380.,
            bottom_height: 220.,
            left_open: true,
            right_open: None,
            bottom_open: None,
            bottom_tool: BottomTool::Console,
            regions: std::array::from_fn(|_| cx.focus_handle()),
            stripe_focus,
            on_left_width_change: None,
            on_right_width_change: None,
            on_bottom_height_change: None,
            on_left_open_change: None,
            on_right_open_change: None,
            on_bottom_open_change: None,
            on_bottom_tool_change: None,
            on_tool_window_press: None,
        };
        this.sync_stripes(cx);
        this
    }

    /// The handle a panel in `slot` uses to hide it.
    pub fn slot(frame: &WeakEntity<AppFrame>, slot: PanelSlot) -> FrameSlot {
        FrameSlot { frame: frame.clone(), slot }
    }

    pub fn title_bar(mut self, view: impl Into<AnyView>) -> Self {
        self.title_bar = view.into();
        self
    }

    pub fn status_bar(mut self, view: impl Into<AnyView>) -> Self {
        self.status_bar = view.into();
        self
    }

    /// Replaces the default left dock bar (the caller then wires its presses).
    pub fn left_stripe(mut self, view: impl Into<AnyView>) -> Self {
        self.left_stripe = view.into();
        self
    }

    pub fn right_stripe(mut self, view: impl Into<AnyView>) -> Self {
        self.right_stripe = view.into();
        self
    }

    /// The docked left tool window (open by default).
    pub fn left(mut self, view: impl Into<AnyView>, cx: &mut Context<Self>) -> Self {
        self.left = Some(view.into());
        self.sync_stripes(cx);
        self
    }

    /// The docked right tool window (closed unless `default_right_open(true)`; opens from the Apollo stripe item).
    pub fn right(mut self, view: impl Into<AnyView>, cx: &mut Context<Self>) -> Self {
        self.right = Some(view.into());
        self.sync_stripes(cx);
        self
    }

    /// The docked bottom tool window for every bottom tool.
    pub fn bottom(mut self, view: impl Into<AnyView>, cx: &mut Context<Self>) -> Self {
        self.bottom = Some(view.into());
        self.sync_stripes(cx);
        self
    }

    /// The bottom panel shown while `tool` is the bottom tool (wins over `bottom`).
    pub fn bottom_tool_panel(mut self, tool: BottomTool, view: impl Into<AnyView>, cx: &mut Context<Self>) -> Self {
        self.bottom_tools[tool as usize] = Some(view.into());
        self.sync_stripes(cx);
        self
    }

    /// The editor area (`bg-hz-surface` panel).
    pub fn editor(mut self, view: impl Into<AnyView>) -> Self {
        self.editor = Some(view.into());
        self
    }

    /// A count badge on a default stripe item (`"issues"`, `"notifications"`, ..).
    pub fn stripe_badge(self, id: impl Into<SharedString>, count: u64, cx: &mut Context<Self>) -> Self {
        let id = id.into();
        if let Some((left, right)) = &self.default_stripes {
            let (left_ids, _) = left_items();
            let stripe = if left_ids.iter().chain(&left_items().1).any(|i| i.id == id) { left } else { right };
            stripe.update(cx, |stripe, cx| {
                stripe.badges.retain(|(i, _)| *i != id);
                stripe.badges.push((id, count));
                cx.notify();
            });
        }
        self
    }

    pub fn left_width(mut self, px: f32) -> Self {
        self.left_width = px;
        self
    }

    pub fn right_width(mut self, px: f32) -> Self {
        self.right_width = px;
        self
    }

    pub fn bottom_height(mut self, px: f32) -> Self {
        self.bottom_height = px;
        self
    }

    pub fn default_left_open(mut self, open: bool, cx: &mut Context<Self>) -> Self {
        self.left_open = open;
        self.sync_stripes(cx);
        self
    }

    pub fn default_right_open(mut self, open: bool, cx: &mut Context<Self>) -> Self {
        self.right_open = Some(open);
        self.sync_stripes(cx);
        self
    }

    pub fn default_bottom_open(mut self, open: bool, cx: &mut Context<Self>) -> Self {
        self.bottom_open = Some(open);
        self.sync_stripes(cx);
        self
    }

    pub fn default_bottom_tool(mut self, tool: BottomTool, cx: &mut Context<Self>) -> Self {
        self.bottom_tool = tool;
        self.sync_stripes(cx);
        self
    }

    pub fn on_left_width_change(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_left_width_change = Some(Rc::new(f));
        self
    }

    pub fn on_right_width_change(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_right_width_change = Some(Rc::new(f));
        self
    }

    pub fn on_bottom_height_change(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_bottom_height_change = Some(Rc::new(f));
        self
    }

    pub fn on_left_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_left_open_change = Some(Rc::new(f));
        self
    }

    pub fn on_right_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_right_open_change = Some(Rc::new(f));
        self
    }

    pub fn on_bottom_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_bottom_open_change = Some(Rc::new(f));
        self
    }

    pub fn on_bottom_tool_change(mut self, f: impl Fn(BottomTool, &mut Window, &mut App) + 'static) -> Self {
        self.on_bottom_tool_change = Some(Rc::new(f));
        self
    }

    /// Every click on a default stripe item: `pressed` is whether it should now be open (items the frame does not map:
    /// History, Outline, Database, Build, Notifications).
    pub fn on_tool_window_press(mut self, f: impl Fn(DockSide, &SharedString, bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_tool_window_press = Some(Rc::new(f));
        self
    }

    pub fn sizes(&self) -> (f32, f32, f32) {
        (self.left_width, self.right_width, self.bottom_height)
    }

    pub fn bottom_tool(&self) -> BottomTool {
        self.bottom_tool
    }

    /// Whether `slot` is shown (open and has content).
    pub fn is_open(&self, slot: PanelSlot) -> bool {
        match slot {
            PanelSlot::Left => self.left.is_some() && self.left_open,
            PanelSlot::Right => self.right.is_some() && self.right_open.unwrap_or(false),
            PanelSlot::Bottom => self.bottom_view().is_some() && self.bottom_open.unwrap_or(false),
        }
    }

    fn bottom_view(&self) -> Option<&AnyView> {
        self.bottom_tools[self.bottom_tool as usize].as_ref().or(self.bottom.as_ref())
    }

    /// Controlled update: no listener call.
    pub fn set_open(&mut self, slot: PanelSlot, open: bool, cx: &mut Context<Self>) {
        match slot {
            PanelSlot::Left => self.left_open = open,
            PanelSlot::Right => self.right_open = Some(open),
            PanelSlot::Bottom => self.bottom_open = Some(open),
        }
        self.sync_stripes(cx);
        cx.notify();
    }

    pub fn set_bottom_tool(&mut self, tool: BottomTool, cx: &mut Context<Self>) {
        if self.bottom_tool != tool {
            self.bottom_tool = tool;
            self.sync_stripes(cx);
            cx.notify();
        }
    }

    pub fn set_size(&mut self, slot: PanelSlot, px: f32, cx: &mut Context<Self>) {
        match slot {
            PanelSlot::Left => self.left_width = px,
            PanelSlot::Right => self.right_width = px,
            PanelSlot::Bottom => self.bottom_height = px,
        }
        cx.notify();
    }

    /// The pressed ids of the default stripes follow the open panels.
    fn sync_stripes(&mut self, cx: &mut Context<Self>) {
        let Some((left, right)) = self.default_stripes.clone() else { return };
        let mut pressed_left: Vec<SharedString> = Vec::new();
        if self.is_open(PanelSlot::Left) {
            pressed_left.push("files".into());
        }
        if self.is_open(PanelSlot::Bottom) {
            pressed_left.push(self.bottom_tool.id().into());
        }
        let pressed_right: Vec<SharedString> =
            if self.is_open(PanelSlot::Right) { vec!["apollo".into()] } else { Vec::new() };
        left.update(cx, |stripe, cx| {
            if stripe.pressed != pressed_left {
                stripe.pressed = pressed_left;
                cx.notify();
            }
        });
        right.update(cx, |stripe, cx| {
            if stripe.pressed != pressed_right {
                stripe.pressed = pressed_right;
                cx.notify();
            }
        });
    }

    /// A user open/close: updates, reports, and returns focus to the stripe when focus was inside a closing panel.
    fn change_open(&mut self, slot: PanelSlot, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open(slot) == open {
            return;
        }
        if !open {
            let region = match slot {
                PanelSlot::Left => R_LEFT,
                PanelSlot::Bottom => R_BOTTOM,
                PanelSlot::Right => R_RIGHT,
            };
            if self.regions[region].contains_focused(window, cx) {
                let item = match slot {
                    PanelSlot::Left => "files",
                    PanelSlot::Right => "apollo",
                    PanelSlot::Bottom => self.bottom_tool.id(),
                };
                let target = self.stripe_focus.iter().find(|(id, _)| id == item).map(|(_, h)| h.clone());
                match target.filter(|_| self.default_stripes.is_some()) {
                    Some(handle) => window.focus(&handle, cx),
                    None => window.focus(&self.regions[R_EDITOR], cx),
                }
            }
        }
        self.set_open(slot, open, cx);
        let listener = match slot {
            PanelSlot::Left => self.on_left_open_change.clone(),
            PanelSlot::Right => self.on_right_open_change.clone(),
            PanelSlot::Bottom => self.on_bottom_open_change.clone(),
        };
        if let Some(f) = listener {
            f(open, window, cx);
        }
    }

    fn hide(&mut self, slot: PanelSlot, window: &mut Window, cx: &mut Context<Self>) {
        self.change_open(slot, false, window, cx);
    }

    fn press(&mut self, side: DockSide, id: &SharedString, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        match (side, id.as_ref()) {
            (DockSide::Left, "files") => self.change_open(PanelSlot::Left, next, window, cx),
            (DockSide::Left, tool @ ("console" | "issues")) => {
                let tool = if tool == "console" { BottomTool::Console } else { BottomTool::Issues };
                // Pressing the other bottom tool while the panel is open switches the tool and keeps the panel.
                if next && tool != self.bottom_tool {
                    self.set_bottom_tool(tool, cx);
                    if let Some(f) = self.on_bottom_tool_change.clone() {
                        f(tool, window, cx);
                    }
                }
                self.change_open(PanelSlot::Bottom, next, window, cx);
            }
            (DockSide::Right, "apollo") => self.change_open(PanelSlot::Right, next, window, cx),
            _ => {}
        }
        if let Some(f) = self.on_tool_window_press.clone() {
            f(side, id, next, window, cx);
        }
    }

    fn cycle_regions(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let m = keystroke.modifiers;
        if keystroke.key != "f6" || m.control || m.alt || m.platform {
            return;
        }
        let present: Vec<usize> = (0..REGIONS)
            .filter(|&r| match r {
                R_LEFT => self.is_open(PanelSlot::Left),
                R_RIGHT => self.is_open(PanelSlot::Right),
                R_BOTTOM => self.is_open(PanelSlot::Bottom),
                R_EDITOR => self.editor.is_some(),
                _ => true,
            })
            .collect();
        let at = present.iter().position(|&r| self.regions[r].contains_focused(window, cx));
        let n = present.len();
        let next = match (at, m.shift) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        cx.stop_propagation();
        // The region's container is not a tab stop: the next tab stop after it is the region's entry point (its
        // roving stop or first focusable control).
        window.focus(&self.regions[present[next]], cx);
        window.focus_next(cx);
    }

    fn region(&self, region: usize, content: impl IntoElement) -> gpui::Stateful<gpui::Div> {
        div().id((self.id.clone(), REGION_NAMES[region])).track_focus(&self.regions[region]).child(content)
    }

    /// A floating panel around a slot view (cached at the slot's size).
    fn panel(&self, region: usize, view: &AnyView, fill: horizon_core::color::Oklch, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let depth = theme.depth.elevation_on(1, fill);
        let body = div()
            .id((self.id.clone(), REGION_NAMES[region]))
            .track_focus(&self.regions[region])
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(view.clone().cached(StyleRefinement::default().size_full()));
        Surface::on(body, depth, theme.radius.card).into_any_element()
    }
}

impl Render for AppFrame {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (oklch, window_radius) = (theme.oklch, theme.radius.window);
        let canvas_depth = theme.depth.elevation_on(4, oklch.canvas);
        let has = [self.is_open(PanelSlot::Left), self.is_open(PanelSlot::Right), self.is_open(PanelSlot::Bottom)];
        let left = has[0].then(|| self.panel(R_LEFT, self.left.as_ref().expect("open left"), oklch.panel, cx));
        let right = has[1].then(|| self.panel(R_RIGHT, self.right.as_ref().expect("open right"), oklch.panel, cx));
        let bottom = has[2].then(|| self.panel(R_BOTTOM, self.bottom_view().expect("open bottom"), oklch.panel, cx));
        let editor = match &self.editor {
            Some(view) => self.panel(R_EDITOR, view, oklch.surface, cx),
            None => {
                let depth = theme.depth.elevation_on(1, oklch.surface);
                Surface::on(div().flex_1().min_h_0().min_w_0(), depth, theme.radius.card).into_any_element()
            }
        };

        let size_listener = |listener: Option<SizeListener>, slot: PanelSlot| {
            let frame = cx.entity().downgrade();
            move |px: f32, window: &mut Window, cx: &mut App| {
                let _ = frame.update(cx, |frame, cx| frame.set_size(slot, px, cx));
                if let Some(f) = &listener {
                    f(px, window, cx);
                }
            }
        };
        let vertical = SplitPane::new((self.id.clone(), "split-bottom"))
            .orientation(Orientation::Vertical)
            .bare(true)
            .fixed(SplitSide::Second)
            .collapsed(!has[2])
            .size(self.bottom_height)
            .min(120.)
            .max(480.)
            .aria_label("Resize bottom panel")
            .on_size_change(size_listener(self.on_bottom_height_change.clone(), PanelSlot::Bottom))
            .first(editor)
            .when_some(bottom, |this, bottom| this.second(bottom));
        let right_split = SplitPane::new((self.id.clone(), "split-right"))
            .bare(true)
            .fixed(SplitSide::Second)
            .collapsed(!has[1])
            .size(self.right_width)
            .min(280.)
            .max(640.)
            .aria_label("Resize right panel")
            .on_size_change(size_listener(self.on_right_width_change.clone(), PanelSlot::Right))
            .first(div().flex().flex_1().min_w_0().child(vertical))
            .when_some(right, |this, right| this.second(right));
        let left_split = SplitPane::new((self.id.clone(), "split-left"))
            .bare(true)
            .fixed(SplitSide::First)
            .collapsed(!has[0])
            .size(self.left_width)
            .min(200.)
            .max(480.)
            .aria_label("Resize left panel")
            .on_size_change(size_listener(self.on_left_width_change.clone(), PanelSlot::Left))
            .when_some(left, |this, left| this.first(left))
            .second(div().flex().flex_1().min_w_0().child(right_split));

        let middle = div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(sp(6.))
            .px(sp(6.))
            .child(self.region(R_LEFT_STRIPE, self.left_stripe.clone().cached(StyleRefinement::default().w(sp(44.)).h_full())).flex_none().h_full())
            .child(div().flex().flex_1().min_w_0().min_h_0().child(left_split))
            .child(self.region(R_RIGHT_STRIPE, self.right_stripe.clone().cached(StyleRefinement::default().w(sp(44.)).h_full())).flex_none().h_full());
        let root = div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .min_h(sp(480.))
            .overflow_hidden()
            .on_key_down(cx.listener(Self::cycle_regions))
            .child(self.region(R_TITLE, self.title_bar.clone().cached(StyleRefinement::default().w_full().h(sp(44.)))).flex_none())
            .child(middle)
            .child(self.region(R_STATUS, self.status_bar.clone().cached(StyleRefinement::default().w_full().h(sp(30.)))).flex_none());
        Surface::on(root, canvas_depth, window_radius)
    }
}
