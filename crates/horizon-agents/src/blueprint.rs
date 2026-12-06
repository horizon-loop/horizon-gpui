//! `Blueprint` (web `ai/Blueprint.tsx`, "Wells and keys"): an architecture canvas. Groups sink as wells, typed nodes
//! rise as cards, and labelled edges join them (solid data, dashed async, dotted dependency). A flow walks the
//! diagram step by step: the current edge animates, past steps stay lit and the next ones are faint. Drag to pan,
//! Cmd/Ctrl+scroll to zoom, double-click a group (or click its label) to open it and Escape to go back up. Arrow keys
//! move between nodes and group labels; + and - zoom, 0 fits. In a narrow column (under 560 px) it shows one level at
//! a time, top to bottom, with closed groups on the overview, and puts the step text over Back and Next.
//!
//! Layout: [`crate::blueprint_layout`] (the web `blueprintLayout.ts`). Look: card `surface`, `shadow-1` + `line-soft`
//! ring, radius `card`; header padding 12 14 (title 14/600, summary 11 `fg-muted` or the breadcrumb; flow menu keycap,
//! zoom well, fullscreen keycap); canvas `panel` with the `hz-grid-bg` dots; groups depth 1 `well` + well shadow,
//! radius `tray`, deeper `surface` 45% with a dashed `line-strong` border; nodes radius `card`, `shadow-1` + `line`
//! ring, a 28 kind chip; edges 1.5 `line-strong`, 8 px arrows; flow edges in `accent`; legend, minimap; step bar.
//!
//! GPUI has no element transforms, so zoom is drawn, not scaled: every box, font size, stroke and icon of the canvas is
//! multiplied by the zoom (the web scales the content layer with a CSS transform). Fullscreen draws the card over the
//! whole window (a deferred, anchored layer); the web uses the Fullscreen API.
//!
//! **Stateful** (an entity): flow, step and level are controlled through [`Blueprint::set_flow`],
//! [`Blueprint::set_step`] and [`Blueprint::set_level`] (two-way: the user's change shows at once and reports through
//! the callbacks); zoom, pan, the keyboard's current item and fullscreen are its own. The animated current edge lives
//! in a small cached view (frames only while a flow step shows, motion is not reduced and `animated` is on).

use horizon_core::sp;
use crate::blueprint_layout::{BlueprintLayout, CORNER, LaidEdge, PortDir, Rect, layout_blueprint};
use crate::workflow_graph::{Seg, dash_into, flatten, paint_grid_dots, rounded};
use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, Bounds, BoxShadow, ClickEvent, Context, ElementId, Entity,
    FocusHandle,
    Focusable, FontWeight, Hsla, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement,
    Path, PathBuilder, PathStyle, Pixels, Point, Render, ScrollWheelEvent, SharedString, StrokeOptions, StyleRefinement,
    Styled, Window, anchored, canvas, deferred, div, point, prelude::*, px,
};
use horizon_chat::look::{Edge, elevation_drops, elevation_with_ring, hairline, ring, tabular};
use horizon_core::components::text::{web_text, zoomed_web_text};
use horizon_core::components::{Button, ButtonVariant, IconButton, Icon, IconName};
use horizon_core::infra::anchor::Align;
use horizon_core::infra::menu::MenuItem;
use horizon_core::{ActiveTheme, Size, Theme, interaction, motion};
use horizon_overlays::DropdownMenu;
use lyon_tessellation::{LineCap, LineJoin};
use std::rc::Rc;
use std::time::Duration;

/// Picks the node's chip colour and glyph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlueprintKind {
    Agent,
    #[default]
    Service,
    Stream,
    Function,
    Store,
    Library,
    External,
}

impl BlueprintKind {
    fn icon(self) -> IconName {
        match self {
            BlueprintKind::Agent => IconName::Sparkles,
            BlueprintKind::Service => IconName::Box,
            BlueprintKind::Stream => IconName::Broadcast,
            BlueprintKind::Function => IconName::Cpu,
            BlueprintKind::Store => IconName::Database,
            BlueprintKind::Library => IconName::Layers,
            BlueprintKind::External => IconName::Globe,
        }
    }

    /// (chip fill, glyph).
    fn chip(self, theme: &Theme) -> (Option<Hsla>, Hsla) {
        let c = &theme.color;
        match self {
            BlueprintKind::Agent => (Some(c.ai_2.opacity(0.12)), c.ai_2),
            BlueprintKind::Service => (Some(c.info_tint), c.info_fg),
            BlueprintKind::Stream => (Some(c.warning_tint), c.warning_fg),
            BlueprintKind::Function => (Some(c.hover_2), c.fg_muted),
            BlueprintKind::Store => (Some(c.success_tint), c.success_fg),
            BlueprintKind::Library => (Some(c.accent_tint), c.accent_fg),
            BlueprintKind::External => (None, c.fg_subtle),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlueprintNode {
    pub id: SharedString,
    pub label: SharedString,
    /// A short mono line under the label: a protocol, a role, a count.
    pub detail: Option<SharedString>,
    pub kind: BlueprintKind,
    /// The group the node sits in; none for the top level.
    pub group: Option<SharedString>,
}

impl BlueprintNode {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, kind: BlueprintKind) -> Self {
        BlueprintNode { id: id.into(), label: label.into(), kind, ..Default::default() }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlueprintGroup {
    pub id: SharedString,
    pub label: SharedString,
    /// The enclosing group, for nested groups.
    pub parent: Option<SharedString>,
}

impl BlueprintGroup {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        BlueprintGroup { id: id.into(), label: label.into(), parent: None }
    }

    pub fn parent(mut self, parent: impl Into<SharedString>) -> Self {
        self.parent = Some(parent.into());
        self
    }
}

/// Solid for data, dashed for async, dotted for a dependency.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlueprintEdgeKind {
    #[default]
    Data,
    Async,
    Dependency,
}

impl BlueprintEdgeKind {
    /// The web `DASH`: (on, off).
    fn dash(self) -> Option<(f32, f32)> {
        match self {
            BlueprintEdgeKind::Data => None,
            BlueprintEdgeKind::Async => Some((5., 5.)),
            BlueprintEdgeKind::Dependency => Some((1.5, 4.)),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlueprintEdge {
    pub from: SharedString,
    pub to: SharedString,
    /// The message, call or data on the edge; drawn as a chip on it.
    pub label: Option<SharedString>,
    pub kind: BlueprintEdgeKind,
}

impl BlueprintEdge {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>) -> Self {
        BlueprintEdge { from: from.into(), to: to.into(), ..Default::default() }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn kind(mut self, kind: BlueprintEdgeKind) -> Self {
        self.kind = kind;
        self
    }
}

/// One step of a flow: the edge it walks and what happens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlueprintStep {
    pub from: SharedString,
    pub to: SharedString,
    pub text: SharedString,
}

impl BlueprintStep {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        BlueprintStep { from: from.into(), to: to.into(), text: text.into() }
    }
}

/// A walk-through of the diagram, picked from the flow menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlueprintFlow {
    pub id: SharedString,
    pub label: SharedString,
    pub steps: Vec<BlueprintStep>,
}

impl BlueprintFlow {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, steps: impl IntoIterator<Item = BlueprintStep>) -> Self {
        BlueprintFlow { id: id.into(), label: label.into(), steps: steps.into_iter().collect() }
    }
}

const ZOOM_MIN: f32 = 0.4;
const ZOOM_MAX: f32 = 2.;
const ZOOM_STEP: f32 = 1.2;
/// Narrow layout below this width of the card (web `NARROW_BELOW`, measured).
pub const BLUEPRINT_NARROW_BELOW: f32 = 560.;
/// Web `hz-flow`: dashoffset 0 → -10 over 0.8 s.
const FLOW_PERIOD: Duration = Duration::from_millis(800);

fn clamp_zoom(z: f32) -> f32 {
    z.clamp(ZOOM_MIN, ZOOM_MAX)
}

/// How a drawn edge relates to the current flow step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum EdgeState {
    Off,
    Past,
    Cur,
    Next,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    zoom: f32,
    x: f32,
    y: f32,
}

type IdHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type StepHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A press on the canvas: where the pointer last was, and whether it has moved far enough to be a drag.
struct Press {
    last: Point<Pixels>,
    start: Point<Pixels>,
}

pub struct Blueprint {
    id: SharedString,
    title: SharedString,
    nodes: Vec<BlueprintNode>,
    groups: Vec<BlueprintGroup>,
    edges: Vec<BlueprintEdge>,
    flows: Vec<BlueprintFlow>,
    flow: Option<SharedString>,
    step: usize,
    level: SharedString,
    height: Option<f32>,
    animated: bool,
    layout: Rc<BlueprintLayout>,
    /// What the layout was built from: level, narrow, a data revision.
    layout_key: Option<(SharedString, bool, u64)>,
    revision: u64,
    view: View,
    /// The reader panned or zoomed: resizes no longer refit.
    touched: bool,
    /// The card's width (0 until measured) and the canvas bounds.
    width: f32,
    canvas_bounds: Option<Bounds<Pixels>>,
    narrow: bool,
    fullscreen: bool,
    press: Option<Press>,
    dragged: bool,
    /// The keyboard's current item (a node or group vid).
    current: Option<String>,
    focus: FocusHandle,
    flow_layer: Entity<FlowLayer>,
    on_node_click: Option<IdHandler>,
    on_flow_change: Option<IdHandler>,
    on_step_change: Option<StepHandler>,
    on_level_change: Option<IdHandler>,
}

impl Blueprint {
    fn eid(&self) -> ElementId {
        ElementId::Name(self.id.clone())
    }

    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Blueprint {
            id: id.into(),
            title: SharedString::default(),
            nodes: Vec::new(),
            groups: Vec::new(),
            edges: Vec::new(),
            flows: Vec::new(),
            flow: None,
            step: 0,
            level: SharedString::default(),
            height: None,
            animated: true,
            layout: Rc::new(BlueprintLayout::default()),
            layout_key: None,
            revision: 0,
            view: View { zoom: 1., x: 0., y: 0. },
            touched: false,
            width: 0.,
            canvas_bounds: None,
            narrow: false,
            fullscreen: false,
            press: None,
            dragged: false,
            current: None,
            focus: cx.focus_handle().tab_stop(true),
            flow_layer: cx.new(|_| FlowLayer::default()),
            on_node_click: None,
            on_flow_change: None,
            on_step_change: None,
            on_level_change: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn nodes(mut self, nodes: impl IntoIterator<Item = BlueprintNode>) -> Self {
        self.nodes = nodes.into_iter().collect();
        self.revision += 1;
        self
    }

    pub fn groups(mut self, groups: impl IntoIterator<Item = BlueprintGroup>) -> Self {
        self.groups = groups.into_iter().collect();
        self.revision += 1;
        self
    }

    pub fn edges(mut self, edges: impl IntoIterator<Item = BlueprintEdge>) -> Self {
        self.edges = edges.into_iter().collect();
        self.revision += 1;
        self
    }

    pub fn flows(mut self, flows: impl IntoIterator<Item = BlueprintFlow>) -> Self {
        self.flows = flows.into_iter().collect();
        self
    }

    /// The flow shown at first (default: the first).
    pub fn default_flow(mut self, id: impl Into<SharedString>) -> Self {
        self.flow = Some(id.into());
        self
    }

    /// The step shown at first (from 0).
    pub fn default_step(mut self, step: usize) -> Self {
        self.step = step;
        self
    }

    /// The open group at first ("" for the whole diagram).
    pub fn default_level(mut self, level: impl Into<SharedString>) -> Self {
        self.level = level.into();
        self
    }

    /// Canvas height in px. Default 420, 380 in a narrow column.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// The current flow edge's dashes travel. Default true; off (or reduced motion) holds them still.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn on_node_click(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_node_click = Some(Rc::new(handler));
        self
    }

    pub fn on_flow_change(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_flow_change = Some(Rc::new(handler));
        self
    }

    pub fn on_step_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_step_change = Some(Rc::new(handler));
        self
    }

    pub fn on_level_change(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_level_change = Some(Rc::new(handler));
        self
    }

    /* ---- controlled updates */

    pub fn set_diagram(
        &mut self,
        title: SharedString,
        nodes: Vec<BlueprintNode>,
        groups: Vec<BlueprintGroup>,
        edges: Vec<BlueprintEdge>,
        flows: Vec<BlueprintFlow>,
        cx: &mut Context<Self>,
    ) {
        let changed = self.nodes != nodes || self.groups != groups || self.edges != edges;
        if changed || self.flows != flows || self.title != title {
            if changed {
                self.revision += 1;
            }
            (self.title, self.nodes, self.groups, self.edges, self.flows) = (title, nodes, groups, edges, flows);
            cx.notify();
        }
    }

    pub fn set_height(&mut self, height: Option<f32>, cx: &mut Context<Self>) {
        if self.height != height {
            self.height = height;
            cx.notify();
        }
    }

    pub fn set_flow(&mut self, flow: Option<SharedString>, cx: &mut Context<Self>) {
        if self.flow != flow {
            self.flow = flow;
            cx.notify();
        }
    }

    pub fn set_step(&mut self, step: usize, cx: &mut Context<Self>) {
        if self.step != step {
            self.step = step;
            cx.notify();
        }
    }

    pub fn set_level(&mut self, level: SharedString, cx: &mut Context<Self>) {
        if self.level != level {
            self.level = level;
            cx.notify();
        }
    }

    pub fn set_animated(&mut self, animated: bool, cx: &mut Context<Self>) {
        self.animated = animated;
        cx.notify();
    }

    /* ---- reads */

    /// The open group ("" for the whole diagram; an unknown id reads as "").
    pub fn level(&self) -> SharedString {
        if self.groups.iter().any(|g| g.id == self.level) { self.level.clone() } else { SharedString::default() }
    }

    fn flow_ref(&self) -> Option<&BlueprintFlow> {
        self.flow.as_ref().and_then(|id| self.flows.iter().find(|f| f.id == *id)).or(self.flows.first())
    }

    /// The flow shown.
    pub fn flow(&self) -> Option<&SharedString> {
        self.flow_ref().map(|f| &f.id)
    }

    /// The current step, clamped to the flow.
    pub fn step(&self) -> usize {
        let len = self.flow_ref().map_or(0, |f| f.steps.len());
        self.step.min(len.saturating_sub(1))
    }

    pub fn zoom(&self) -> f32 {
        self.view.zoom
    }

    pub fn is_narrow(&self) -> bool {
        self.narrow
    }

    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// The keyboard's current node or group (`n:<id>` / `g:<id>`).
    pub fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// The layout of the open level.
    pub fn layout(&mut self) -> Rc<BlueprintLayout> {
        self.relayout();
        self.layout.clone()
    }

    fn relayout(&mut self) {
        let level = self.level();
        let key = (level.clone(), self.narrow, self.revision);
        if self.layout_key.as_ref() == Some(&key) {
            return;
        }
        let margin = if self.narrow { (14., 14., 44.) } else { (16., 16., 44.) };
        self.layout = Rc::new(layout_blueprint(&self.nodes, &self.groups, &self.edges, &level, self.narrow, margin));
        self.layout_key = Some(key);
        // A new level or layout fits again.
        self.touched = false;
        self.current = None;
    }

    fn canvas_height(&self) -> f32 {
        self.height.unwrap_or(if self.narrow { 380. } else { 420. })
    }

    /// The canvas size (measured; the layout's width and the canvas height before the first layout).
    fn viewport(&self) -> (f32, f32) {
        match self.canvas_bounds {
            Some(b) => (f32::from(b.size.width), f32::from(b.size.height)),
            None => (self.layout.width, self.canvas_height()),
        }
    }

    /// Fit: scaled down to the canvas when the level is bigger, never up; centred across, from the top down.
    fn fit_view(&self) -> View {
        let (vw, vh) = self.viewport();
        let (lw, lh) = (self.layout.width.max(1.), self.layout.height.max(1.));
        let zoom = clamp_zoom(1f32.min(vw / lw).min(vh / lh));
        View { zoom, x: ((vw - lw * zoom) / 2.).round(), y: 0. }
    }

    /* ---- actions */

    pub fn zoom_at(&mut self, factor: f32, at: Option<(f32, f32)>, cx: &mut Context<Self>) {
        let (vw, vh) = self.viewport();
        let (ax, ay) = at.unwrap_or((vw / 2., vh / 2.));
        self.touched = true;
        let v = self.view;
        let z = clamp_zoom(v.zoom * factor);
        self.view = View { zoom: z, x: ax - (ax - v.x) * z / v.zoom, y: ay - (ay - v.y) * z / v.zoom };
        cx.notify();
    }

    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.touched = false;
        self.view = self.fit_view();
        cx.notify();
    }

    /// Moves to step `index` of the flow (clamped).
    pub fn go(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.flow_ref().map_or(0, |f| f.steps.len());
        let next = index.min(len.saturating_sub(1));
        self.step = next;
        cx.notify();
        if let Some(handler) = self.on_step_change.clone() {
            handler(next, window, cx);
        }
    }

    pub fn choose_flow(&mut self, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.flow = Some(id.clone());
        if let Some(handler) = self.on_flow_change.clone() {
            handler(&id, window, cx);
        }
        self.go(0, window, cx);
    }

    /// Opens a group's level ("" for the overview).
    pub fn open_level(&mut self, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.level = id.clone();
        cx.notify();
        if let Some(handler) = self.on_level_change.clone() {
            handler(&id, window, cx);
        }
    }

    /// Goes up one level.
    pub fn up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let level = self.level();
        if level.is_empty() {
            return;
        }
        let parent = self.groups.iter().find(|g| g.id == level).and_then(|g| g.parent.clone()).unwrap_or_default();
        self.open_level(parent, window, cx);
    }

    pub fn toggle_fullscreen(&mut self, cx: &mut Context<Self>) {
        self.fullscreen = !self.fullscreen;
        self.canvas_bounds = None;
        cx.notify();
    }

    fn click_node(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.dragged) {
            return;
        }
        self.current = Some(format!("n:{}", self.nodes[index].id));
        let id = self.nodes[index].id.clone();
        if let Some(handler) = self.on_node_click.clone() {
            handler(&id, window, cx);
        }
        cx.notify();
    }

    fn click_group(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.dragged) {
            return;
        }
        let id = self.groups[index].id.clone();
        self.open_level(id, window, cx);
    }

    /// Items the arrow keys move between: group labels (or closed group cards) and nodes.
    fn focusables(&self) -> Vec<(String, Rect)> {
        let l = &self.layout;
        let groups = l.groups.iter().map(|g| {
            let r = if g.collapsed { g.rect } else { Rect { w: g.rect.w.min(160.), h: 28., ..g.rect } };
            (g.vid.clone(), r)
        });
        groups.chain(l.nodes.iter().map(|n| (n.vid.clone(), n.rect))).collect()
    }

    /// Pans so `r` (diagram coordinates) is 8 px inside the canvas.
    fn reveal(&mut self, r: Rect) {
        let (vw, vh) = self.viewport();
        let v = self.view;
        let (left, top) = (v.x + r.x * v.zoom, v.y + r.y * v.zoom);
        let (right, bottom) = (left + r.w * v.zoom, top + r.h * v.zoom);
        let dx = if left < 8. { 8. - left } else if right > vw - 8. { vw - 8. - right } else { 0. };
        let dy = if top < 8. { 8. - top } else if bottom > vh - 8. { vh - 8. - bottom } else { 0. };
        if dx != 0. || dy != 0. {
            self.view = View { x: v.x + dx, y: v.y + dy, ..v };
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.modifiers.alt || k.modifiers.control || k.modifiers.platform {
            return;
        }
        let key = k.key.as_str();
        match key {
            "+" | "=" => return self.zoom_at(ZOOM_STEP, None, cx),
            "-" => return self.zoom_at(1. / ZOOM_STEP, None, cx),
            "0" => return self.fit(cx),
            "escape" if self.fullscreen => {
                cx.stop_propagation();
                return self.toggle_fullscreen(cx);
            }
            "escape" if !self.level().is_empty() => {
                cx.stop_propagation();
                return self.up(window, cx);
            }
            "enter" | "space" => {
                let Some(vid) = self.current.clone() else { return };
                cx.stop_propagation();
                if let Some(id) = vid.strip_prefix("n:") {
                    if let Some(i) = self.nodes.iter().position(|n| n.id.as_ref() == id) {
                        self.click_node(i, window, cx);
                    }
                } else if let Some(id) = vid.strip_prefix("g:") {
                    self.open_level(SharedString::from(id.to_owned()), window, cx);
                }
                return;
            }
            _ => {}
        }
        let dir = match key {
            "right" => (1., 0.),
            "left" => (-1., 0.),
            "down" => (0., 1.),
            "up" => (0., -1.),
            _ => return,
        };
        let items = self.focusables();
        cx.stop_propagation();
        let Some(here) = self.current.as_ref().and_then(|c| items.iter().find(|(v, _)| v == c)).cloned() else {
            self.current = items.first().map(|(v, _)| v.clone());
            cx.notify();
            return;
        };
        let (hx, hy) = here.1.centre();
        let best = items
            .iter()
            .filter(|(v, _)| *v != here.0)
            .filter_map(|(v, r)| {
                let (x, y) = r.centre();
                let (dx, dy) = (x - hx, y - hy);
                let along = dx * dir.0 + dy * dir.1;
                (along > 4.).then(|| (v, *r, along + (dx * dir.1 + dy * dir.0).abs() * 2.))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((vid, rect, _)) = best {
            self.current = Some(vid.clone());
            self.reveal(rect);
            cx.notify();
        }
    }

    fn local_point(&self, position: Point<Pixels>) -> (f32, f32) {
        match self.canvas_bounds {
            Some(b) => (f32::from(position.x - b.origin.x), f32::from(position.y - b.origin.y)),
            None => (0., 0.),
        }
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.dragged = false;
        self.press = Some(Press { last: event.position, start: event.position });
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(press) = &mut self.press else { return };
        if event.pressed_button != Some(MouseButton::Left) {
            self.press = None;
            return;
        }
        if !self.dragged {
            let d = event.position - press.start;
            if f32::from(d.x).hypot(f32::from(d.y)) < 4. {
                return;
            }
            self.dragged = true;
        }
        let d = event.position - press.last;
        press.last = event.position;
        self.touched = true;
        self.view.x += f32::from(d.x);
        self.view.y += f32::from(d.y);
        cx.notify();
    }

    fn on_wheel(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !event.modifiers.platform && !event.modifiers.control {
            return;
        }
        cx.stop_propagation();
        let dy = f32::from(event.delta.pixel_delta(px(16.)).y);
        let at = self.local_point(event.position);
        self.zoom_at((dy * 0.0025).exp(), Some(at), cx);
    }

    /* ---- drawing */

    fn edge_states(&self) -> Vec<(String, EdgeState)> {
        let mut states: Vec<(String, EdgeState)> = Vec::new();
        let Some(flow) = self.flow_ref() else { return states };
        let index = self.step();
        for (i, s) in flow.steps.iter().enumerate() {
            let (Some(a), Some(b)) = (self.layout.visual_of(&s.from, true), self.layout.visual_of(&s.to, false)) else {
                continue;
            };
            let key = format!("{a}>{b}");
            let st = match i.cmp(&index) {
                std::cmp::Ordering::Less => EdgeState::Past,
                std::cmp::Ordering::Equal => EdgeState::Cur,
                std::cmp::Ordering::Greater => EdgeState::Next,
            };
            match states.iter_mut().find(|(k, _)| *k == key) {
                Some((_, was)) => {
                    if st == EdgeState::Cur || (st == EdgeState::Past && *was == EdgeState::Next) {
                        *was = st;
                    }
                }
                None => states.push((key, st)),
            }
        }
        states
    }

    fn header(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let narrow = self.narrow;
        let level = self.level();
        let zoom = self.view.zoom;
        let breadcrumb = (!level.is_empty()).then(|| self.breadcrumb(&level, window, cx));
        let flow_menu = self.flow_menu(cx);
        let fullscreen = IconButton::new((self.eid(), "fullscreen"), if self.fullscreen { IconName::Minimize } else { IconName::Maximize })
            .label(if self.fullscreen { "Exit full screen" } else { "Full screen" })
            .variant(ButtonVariant::Secondary)
            .size(Size::Sm)
            .round(true)
            .on_click(cx.listener(|this, _, _, cx| this.toggle_fullscreen(cx)));
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let title = div()
            .min_w_0()
            .when(!narrow, |d| d.truncate())
            .when(narrow, |d| d.flex_1())
            .text_size(px(t.md.size))
            .line_height(px(t.md.line_height))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c.fg)
            .child(web_text(self.title.clone()));
        if narrow {
            return div()
                .flex()
                .flex_col()
                .gap(sp(8.))
                .px(sp(14.)) // web: `px-3.5`
                .py(sp(12.))
                .child(div().flex().items_center().gap(sp(8.)).child(title).child(fullscreen))
                .when(breadcrumb.is_some() || flow_menu.is_some(), |this| {
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(sp(8.))
                            .children(breadcrumb)
                            .child(div().flex_1())
                            .children(flow_menu),
                    )
                })
                .into_any_element();
        }
        let (groups, nodes) = (self.groups.len(), self.nodes.len());
        let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let summary: Vec<String> = [
            (groups > 0).then(|| plural(groups, "group", "groups")),
            Some(plural(nodes, "node", "nodes")),
            Some("drag to pan".into()),
            Some("⌘ scroll to zoom".into()),
            (groups > 0).then(|| "double-click a group to open it".into()),
        ]
        .into_iter()
        .flatten()
        .collect();
        let zoom_button = |id: &'static str, icon: IconName, label: &'static str, disabled: bool| {
            IconButton::new((self.eid(), id), icon).label(label).variant(ButtonVariant::Ghost).size(Size::Sm).round(true).disabled(disabled)
        };
        // web: `h-hz-control-sm px-0.5 gap-0.5` around 26 px keys: centred both ways, no vertical padding
        let well = div()
            .debug_selector(|| "hz-zoom-well".into())
            .flex()
            .flex_none()
            .h(sp(26.))
            .items_center()
            .gap(sp(2.))
            .rounded_full()
            .px(sp(2.))
            .bg(c.well)
            .shadow(theme.depth.well.box_shadows())
            .child(
                zoom_button("zoom-out", IconName::Minus, "Zoom out", zoom <= ZOOM_MIN)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_at(1. / ZOOM_STEP, None, cx))),
            )
            .child(percent(zoom, theme))
            .child(
                zoom_button("zoom-in", IconName::Plus, "Zoom in", zoom >= ZOOM_MAX)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_at(ZOOM_STEP, None, cx))),
            )
            .child(zoom_button("fit", IconName::Scan, "Fit to view", false).on_click(cx.listener(|this, _, _, cx| this.fit(cx))));
        div()
            .flex()
            .items_center()
            .gap(sp(10.))
            .px(sp(14.)) // web: `px-3.5`
            .py(sp(12.))
            .child(div().flex().flex_col().min_w_0().flex_1().child(title).child(match breadcrumb {
                Some(crumbs) => crumbs,
                None => div()
                    .truncate()
                    .text_size(px(t.xs.size))
                    .line_height(px(t.xs.line_height))
                    .text_color(c.fg_muted)
                    .child(web_text(SharedString::from(summary.join(" · "))))
                    .into_any_element(),
            }))
            .children(flow_menu)
            .child(well)
            .child(fullscreen)
            .into_any_element()
    }

    fn breadcrumb(&mut self, level: &SharedString, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut crumbs: Vec<BlueprintGroup> = Vec::new();
        let mut at = self.groups.iter().find(|g| g.id == *level);
        while let Some(g) = at {
            if crumbs.len() >= 64 {
                break;
            }
            crumbs.insert(0, g.clone());
            at = g.parent.as_ref().and_then(|p| self.groups.iter().find(|g| g.id == *p));
        }
        let back_id: gpui::ElementId = (self.eid(), "up").into();
        let focus = interaction::focus(&back_id, window, cx);
        let theme = cx.theme();
        let c = &theme.color;
        let (hover, fg) = (c.hover, c.fg);
        let last = crumbs.len().saturating_sub(1);
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(sp(5.)) // web: `gap-[5px]`
            .text_size(px(theme.text.sm.size))
            .line_height(px(theme.text.sm.line_height))
            .text_color(c.fg_muted)
            .child(
                div()
                    .id(back_id)
                    .ml(sp(-4.)) // optical: web `-ml-1`
                    .size(sp(20.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .track_focus(&focus.handle)
                    .hover(move |s| s.bg(hover).text_color(fg))
                    .on_click(cx.listener(|this, _, window, cx| this.up(window, cx)))
                    .child(Icon::new(IconName::ChevronLeft).size(sp(14.))),
            )
            .child(
                div()
                    .id((self.eid(), "overview"))
                    .flex_none()
                    .cursor_pointer()
                    .hover(move |s| s.text_color(fg))
                    .on_click(cx.listener(|this, _, window, cx| this.open_level(SharedString::default(), window, cx)))
                    .child(web_text("Overview")),
            )
            .children(crumbs.into_iter().enumerate().map(|(i, g)| {
                let id = g.id.clone();
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(sp(5.)) // web: `gap-[5px]`
                    .child(div().text_color(c.fg_subtle).child(web_text("/")))
                    .child(if i == last {
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg)
                            .child(web_text(g.label))
                            .into_any_element()
                    } else {
                        div()
                            .id((self.eid(), SharedString::from(format!("crumb-{}", g.id))))
                            .truncate()
                            .cursor_pointer()
                            .hover(move |s| s.text_color(fg))
                            .on_click(cx.listener(move |this, _, window, cx| this.open_level(id.clone(), window, cx)))
                            .child(web_text(g.label))
                            .into_any_element()
                    })
            }))
            .into_any_element()
    }

    fn flow_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let flow = self.flow_ref()?.clone();
        let this = cx.entity().downgrade();
        let items = vec![
            MenuItem::radio("flows", flow.id.clone(), self.flows.iter().map(|f| (f.id.clone(), f.label.clone()))).on_value_change(
                move |id, window, cx| {
                    this.update(cx, |bp, cx| bp.choose_flow(id, window, cx)).ok();
                },
            ),
        ];
        let id = self.eid();
        Some(
            DropdownMenu::new((self.eid(), "flow-menu"), items)
                .align(Align::End)
                .trigger_with(move |toggle| {
                    Button::new((id, "flow"), flow.label.clone())
                        .variant(ButtonVariant::Secondary)
                        .size(Size::Sm)
                        .leading(IconName::Play)
                        .trailing(IconName::ChevronDown)
                        .aria_label(SharedString::from(format!("Flow: {}", flow.label)))
                        .on_click(move |event, window, cx| toggle.toggle(event.is_keyboard(), window, cx))
                })
                .into_any_element(),
        )
    }

    fn step_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let flow = self.flow_ref()?.clone();
        let index = self.step();
        let current = flow.steps.get(index)?.clone();
        let len = flow.steps.len();
        let narrow = self.narrow;
        let chip = self.edges.iter().find(|e| e.from == current.from && e.to == current.to).and_then(|e| e.label.clone());
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let dots = div().flex().flex_none().gap(sp(4.)).children((0..len).map(|i| {
            let dot = div().h(sp(6.)).rounded_full();
            match i.cmp(&index) {
                std::cmp::Ordering::Less => dot.w(sp(6.)).bg(c.accent.opacity(0.5)),
                std::cmp::Ordering::Equal => dot.w(sp(16.)).bg(c.accent),
                std::cmp::Ordering::Greater => dot.w(sp(6.)).bg(c.line_strong),
            }
        }));
        let count = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(px(t.xs.size))
            .line_height(px(t.xs.line_height))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c.accent_fg)
            .child(web_text(SharedString::from(format!("Step {} of {len}", index + 1))));
        let chip = chip.map(|label| {
            div()
                .flex()
                .flex_none()
                .h(sp(18.)) // web: `h-[18px]`
                .items_center()
                .whitespace_nowrap()
                .rounded_full()
                .bg(c.accent_tint)
                .px(sp(7.)) // web: `px-[7px]`
                .font_family(theme.font.mono.clone())
                .text_size(px(t.xs.size))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.accent_fg)
                .child(web_text(label))
        });
        let text = div()
            .text_size(px(t.sm.size))
            .line_height(px(t.sm.line_height))
            .text_color(c.fg)
            .child(web_text(current.text.clone()));
        if narrow {
            let back = Button::new((self.eid(), "back"), "Back")
                .variant(ButtonVariant::Secondary)
                .size(Size::Lg)
                .px(sp(16.))
                .flex_1()
                .leading(IconName::ChevronLeft)
                .disabled(index == 0)
                .on_click(cx.listener(move |this, _, window, cx| this.go(index.saturating_sub(1), window, cx)));
            let next = Button::new((self.eid(), "next"), "Next")
                .variant(ButtonVariant::Primary)
                .size(Size::Lg)
                .px(sp(16.))
                .flex_1()
                .trailing(IconName::ChevronRight)
                .disabled(index + 1 >= len)
                .on_click(cx.listener(move |this, _, window, cx| this.go(index + 1, window, cx)));
            return Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(sp(8.))
                    .px(sp(14.)) // web: `px-3.5 pb-3.5`
                    .pt(sp(12.))
                    .pb(sp(14.)) // web: `pb-3.5`
                    .child(div().flex().items_center().gap(sp(8.)).child(dots).child(count).child(div().flex_1()).children(chip))
                    .child(text)
                    .child(div().flex().gap(sp(8.)).child(back).child(next))
                    .into_any_element(),
            );
        }
        let arrow = |id: &'static str, icon: IconName, label: &'static str, disabled: bool| {
            IconButton::new((self.eid(), id), icon)
                .label(label)
                .variant(ButtonVariant::Secondary)
                .size(Size::Sm)
                .round(true)
                .disabled(disabled)
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap(sp(10.))
                .px(sp(14.)) // web: `px-3.5`
                .py(sp(10.))
                .shadow(vec![hairline(Edge::Top, c.line)])
                .child(
                    arrow("prev", IconName::ChevronLeft, "Previous step", index == 0)
                        .on_click(cx.listener(move |this, _, window, cx| this.go(index.saturating_sub(1), window, cx))),
                )
                .child(
                    arrow("next", IconName::ChevronRight, "Next step", index + 1 >= len)
                        .on_click(cx.listener(move |this, _, window, cx| this.go(index + 1, window, cx))),
                )
                .child(dots)
                .child(count)
                .child(text.min_w_0().flex_1())
                .children(chip)
                .into_any_element(),
        )
    }

    /// The canvas: dot grid, the zoomed and panned diagram, legend and minimap (or the narrow zoom pill).
    fn canvas(&mut self, focused: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let layout = self.layout.clone();
        let states = self.edge_states();
        let state_of = |key: &str| states.iter().find(|(k, _)| k == key).map_or(EdgeState::Off, |(_, s)| *s);
        let lit: Vec<String> = self
            .flow_ref()
            .and_then(|f| f.steps.get(self.step()))
            .map(|s| [self.layout.visual_of(&s.from, true), self.layout.visual_of(&s.to, false)].into_iter().flatten().collect())
            .unwrap_or_default();
        let v = self.view;
        let z = v.zoom;
        let narrow = self.narrow;
        let current = self.current.clone().filter(|_| focused);
        let s = move |value: f32| px(value * z);
        let at_x = move |x: f32| px(v.x + x * z);
        let at_y = move |y: f32| px(v.y + y * z);

        // The current edge animates in its own cached layer; the rest are one canvas.
        let reduced = motion::reduced(cx);
        let animate = self.animated && !reduced;
        let theme = cx.theme();
        let c = &theme.color;
        let mut cur_edges: Vec<Vec<(f32, f32)>> = Vec::new();
        let mut plain: Vec<(Vec<(f32, f32)>, Option<(f32, f32)>, f32, Hsla, Hsla)> = Vec::new();
        let local = |e: &LaidEdge| e.points.iter().map(|&(x, y)| (v.x + x * z, v.y + y * z)).collect::<Vec<_>>();
        for e in &layout.edges {
            let st = state_of(&e.key);
            let (dash, width, color, head) = match st {
                EdgeState::Off => (e.kind.dash(), 1.5, c.line_strong, c.line_strong),
                EdgeState::Past => (e.kind.dash(), 1.5, c.accent, c.accent),
                EdgeState::Cur => {
                    cur_edges.push(local(e));
                    if animate {
                        continue;
                    }
                    (Some((6., 4.)), 2.25, c.accent, c.accent)
                }
                EdgeState::Next => (Some((4., 4.)), 1.5, c.accent.opacity(0.45), c.accent),
            };
            plain.push((local(e), dash.map(|(on, off)| (on * z, off * z)), width * z, color, head));
        }
        let glow = c.accent.opacity(0.7 * 0.25);
        let glows: Vec<Vec<(f32, f32)>> = if animate { Vec::new() } else { cur_edges.clone() };
        let edges_canvas = canvas(
            move |bounds, _, _| {
                let o = bounds.origin;
                let mut out: Vec<(Path<Pixels>, Hsla)> = Vec::new();
                for pts in &glows {
                    if let Some(p) = stroke_path(pts, None, (2.25 + 6.) * z, CORNER * z, o, 0.) {
                        out.push((p, glow));
                    }
                }
                for (pts, dash, width, color, head) in &plain {
                    if let Some(p) = stroke_path(pts, *dash, *width, CORNER * z, o, 0.) {
                        out.push((p, *color));
                    }
                    if let Some(p) = arrow_path(pts, 8. * z, o) {
                        out.push((p, *head));
                    }
                }
                out
            },
            |_, paths, window, _| {
                for (path, color) in paths {
                    window.paint_path(path, color);
                }
            },
        )
        .absolute()
        .inset_0();
        self.flow_layer.update(cx, |layer, cx| {
            let next = FlowLayer { edges: if animate { cur_edges.clone() } else { Vec::new() }, zoom: z, animated: animate };
            if *layer != next {
                *layer = next;
                cx.notify();
            }
        });

        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let ring_color = c.focus_ring;
        let well_shadows = theme.depth.well.box_shadows();
        let current_shadows = {
            let mut s = elevation_drops(theme, 2);
            s.push(ring(6., c.accent.opacity(0.18)));
            s.push(ring(2., c.accent));
            s
        };
        let groups_open = layout.groups.iter().filter(|g| !g.collapsed).map(|g| {
            let group = &self.groups[g.group];
            let index = g.group;
            let r = g.rect;
            let label_id = SharedString::from(format!("group-{}", group.id));
            let base = div()
                .id((self.eid(), SharedString::from(format!("well-{}", group.id))))
                .absolute()
                .left(at_x(r.x))
                .top(at_y(r.y))
                .w(s(r.w))
                .h(s(r.h))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() >= 2 {
                        this.click_group(index, window, cx);
                    }
                }));
            let base = if g.depth <= 1 {
                base.rounded(s(theme.radius.tray)).bg(c.well).shadow(well_shadows.clone())
            } else {
                base.rounded(s(theme.radius.card)).border(px(1.)).border_dashed().border_color(c.line_strong).bg(c.surface.opacity(0.45))
            };
            let focused_label = current.as_deref() == Some(g.vid.as_str());
            let label = div()
                .id((self.eid(), label_id))
                .absolute()
                .top(s(9.))
                .map(|d| if narrow { d.right(s(12.)) } else { d.left(s(12.)) })
                .flex()
                .items_center()
                .gap(s(6.))
                .rounded(s(theme.radius.chip))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| this.click_group(index, window, cx)))
                .child(caps_tracked(&group.label, 10., 12., z, 0.1, FontWeight::MEDIUM, c.fg_subtle, theme))
                .child(
                    div()
                        .font_family(theme.font.mono.clone())
                        .text_size(s(10.))
                        .line_height(s(12.))
                        .text_color(c.fg_subtle.opacity(0.7))
                        .child(zoomed_web_text(SharedString::from(g.count.to_string()), z)),
                )
                .when(focused_label, |d| d.child(interaction::focus_ring(theme.radius.chip * z, ring_color)));
            base.child(label).into_any_element()
        });
        let groups_open: Vec<AnyElement> = groups_open.collect();
        let groups_closed: Vec<AnyElement> = layout
            .groups
            .iter()
            .filter(|g| g.collapsed)
            .map(|g| {
                let group = &self.groups[g.group];
                let index = g.group;
                let r = g.rect;
                let hover = c.hover;
                let is_lit = lit.contains(&g.vid);
                div()
                    .id((self.eid(), SharedString::from(format!("card-{}", group.id))))
                    .absolute()
                    .left(at_x(r.x))
                    .top(at_y(r.y))
                    .w(s(r.w))
                    .h(s(r.h))
                    .flex()
                    .items_center()
                    .gap(s(9.))
                    .rounded(s(theme.radius.card))
                    .px(s(10.))
                    .bg(c.well)
                    .shadow(if is_lit { current_shadows.clone() } else { well_shadows.clone() })
                    .cursor_pointer()
                    .hover(move |st| st.bg(hover))
                    .on_click(cx.listener(move |this, _, window, cx| this.click_group(index, window, cx)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(s(t.base.size))
                                    .line_height(s(t.base.line_height))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.fg)
                                    .child(zoomed_web_text(group.label.clone(), z)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .font_family(theme.font.mono.clone())
                                    .text_size(s(t.xs.size))
                                    .line_height(s(t.xs.line_height))
                                    .text_color(c.fg_muted)
                                    .child(zoomed_web_text(
                                        SharedString::from(format!(
                                            "{} {}",
                                            g.nodes,
                                            if g.nodes == 1 { "node" } else { "nodes" }
                                        )),
                                        z,
                                    )),
                            ),
                    )
                    .child(Icon::new(IconName::ChevronRight).size(s(14.)).color(c.fg_subtle))
                    .when(current.as_deref() == Some(g.vid.as_str()), |d| {
                        d.child(interaction::focus_ring(theme.radius.card * z, ring_color))
                    })
                    .into_any_element()
            })
            .collect();
        let nodes: Vec<AnyElement> = layout
            .nodes
            .iter()
            .map(|n| {
                let node = &self.nodes[n.node];
                let index = n.node;
                let r = n.rect;
                let (chip_fill, glyph) = node.kind.chip(theme);
                let is_lit = lit.contains(&n.vid);
                let external = node.kind == BlueprintKind::External;
                let rest: Vec<BoxShadow> = if is_lit {
                    current_shadows.clone()
                } else if external {
                    Vec::new()
                } else {
                    elevation_with_ring(theme, 1, c.line)
                };
                let hover = (!is_lit && !external).then(|| elevation_with_ring(theme, 2, c.line));
                div()
                    .id((self.eid(), SharedString::from(format!("node-{}", node.id))))
                    .absolute()
                    .left(at_x(r.x))
                    .top(at_y(r.y))
                    .w(s(r.w))
                    .h(s(r.h))
                    .flex()
                    .items_center()
                    .gap(s(9.))
                    .rounded(s(theme.radius.card))
                    .px(s(10.))
                    .when(!external, |d| d.bg(c.surface))
                    .when(external, |d| d.border(px(1.)).border_dashed().border_color(c.line_strong))
                    .shadow(rest)
                    .cursor_pointer()
                    .when_some(hover, |d, hover| d.hover(move |st| st.shadow(hover.clone())))
                    .on_click(cx.listener(move |this, _, window, cx| this.click_node(index, window, cx)))
                    .child(
                        div()
                            .size(s(28.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(s(theme.radius.key))
                            .when_some(chip_fill, |d, fill| d.bg(fill))
                            .child(Icon::new(node.kind.icon()).size(s(16.)).color(glyph)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(s(t.base.size))
                                    .line_height(s(t.base.line_height))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.fg)
                                    .child(zoomed_web_text(node.label.clone(), z)),
                            )
                            .when_some(node.detail.clone(), |d, detail| {
                                d.child(
                                    div()
                                        .truncate()
                                        .font_family(theme.font.mono.clone())
                                        .text_size(s(t.xs.size))
                                        .line_height(s(t.xs.line_height))
                                        .text_color(c.fg_muted)
                                        .child(zoomed_web_text(detail, z)),
                                )
                            }),
                    )
                    .when(current.as_deref() == Some(n.vid.as_str()), |d| {
                        d.child(interaction::focus_ring(theme.radius.card * z, ring_color))
                    })
                    .into_any_element()
            })
            .collect();
        let ports = layout.ports.iter().map(|p| {
            let r = p.rect;
            div()
                .absolute()
                .left(at_x(r.x))
                .top(at_y(r.y))
                .w(s(r.w))
                .h(s(r.h))
                .flex()
                .items_center()
                .justify_center()
                .gap(s(4.))
                .whitespace_nowrap()
                .rounded_full()
                .border(px(1.))
                .border_dashed()
                .border_color(c.line_strong)
                .bg(c.surface)
                .px(s(10.))
                .text_size(s(t.xs.size))
                .line_height(s(t.xs.line_height))
                .text_color(c.fg_muted)
                .when(p.dir == PortDir::In, |d| d.child(Icon::new(IconName::CornerDownRight).size(s(12.))))
                .child(zoomed_web_text(SharedString::from(p.label.clone()), z))
        });
        // Web: `ring-1` chips centred on the label point, the whole canvas scaled by the zoom; the next steps' chips
        // at 75% opacity. CSS fades the chip as one layer, the ring only outside the box. GPUI fades each primitive,
        // and a spread-shadow ring is drawn under the whole box (it would show through the faded fill), so the ring
        // is a border band around the chip instead.
        let chips = layout.edges.iter().filter_map(|e| {
            let (x, y, text) = e.label.clone()?;
            let st = state_of(&e.key);
            let (fill, fg, ring_color) = match st {
                EdgeState::Off => (c.surface, c.fg_muted, c.line),
                EdgeState::Cur => (c.accent_tint, c.accent_fg, c.accent.opacity(0.35)),
                _ => (c.surface, c.accent_fg, c.accent.opacity(0.35)),
            };
            // At its exact advance (GPUI ceils text widths: up to a px wider than the web's chip).
            let text = SharedString::from(text);
            let run = window.text_style().to_run(text.len());
            let width = window.text_system().shape_line(text.clone(), px(t.xs.size * z), &[run], None).width;
            let label = div().flex_none().w(width).whitespace_nowrap().child(zoomed_web_text(text, z));
            let radius = theme.radius.chip * z;
            Some(
                div().absolute().left(at_x(x)).top(at_y(y)).size_0().flex().items_center().justify_center().child(
                    div()
                        .flex_none()
                        .border(px(z))
                        .border_color(ring_color)
                        .rounded(px(radius + z))
                        .when(st == EdgeState::Next, |d| d.opacity(0.75))
                        .child(
                            div()
                                .h(s(18.))
                                .flex()
                                .items_center()
                                .whitespace_nowrap()
                                .rounded(px(radius))
                                .bg(fill)
                                .px(s(6.))
                                .text_size(s(t.xs.size))
                                .line_height(s(18.))
                                .text_color(fg)
                                .child(label),
                        ),
                ),
            )
        });

        let (vw, vh) = self.viewport();
        let legend = (!narrow && !layout.edges.is_empty()).then(|| {
            let kinds: Vec<BlueprintEdgeKind> = [BlueprintEdgeKind::Data, BlueprintEdgeKind::Async, BlueprintEdgeKind::Dependency]
                .into_iter()
                .filter(|k| layout.edges.iter().any(|e| e.kind == *k))
                .collect();
            let has_flow = self.flow_ref().is_some_and(|f| !f.steps.is_empty());
            let sample = |dash: Option<(f32, f32)>, width: f32, color: Hsla, label: &'static str| {
                div()
                    .flex()
                    .items_center()
                    .gap(sp(5.)) // web: `gap-[5px]`
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                let y = f32::from(bounds.size.height) / 2.;
                                stroke_path(&[(0., y), (18., y)], dash, width, 0., bounds.origin, 0.)
                            },
                            move |_, path, window, _| {
                                if let Some(path) = path {
                                    window.paint_path(path, color);
                                }
                            },
                        )
                        .w(sp(18.))
                        .h(sp(4.)),
                    )
                    .child(web_text(label))
            };
            div()
                .absolute()
                .bottom(px(10.))
                .left(px(14.)) // web: `left-3.5`
                .flex()
                .gap(sp(12.))
                .text_size(px(t.xs.size))
                .line_height(px(t.xs.line_height))
                .text_color(c.fg_muted)
                .children(kinds.into_iter().map(|k| match k {
                    BlueprintEdgeKind::Data => sample(None, 1.5, c.line_strong, "data"),
                    BlueprintEdgeKind::Async => sample(Some((3., 3.)), 1.5, c.line_strong, "async"),
                    BlueprintEdgeKind::Dependency => sample(Some((0.01, 4.)), 2., c.line_strong, "dependency"),
                }))
                .when(has_flow, |d| d.child(sample(None, 2., c.accent, "flow")))
        });
        let minimap = (!narrow && !layout.outline.is_empty()).then(|| {
            let (w, h, p) = (104f32, 60f32, 3f32);
            let (lw, lh) = (layout.width.max(1.), layout.height.max(1.));
            let k = ((w - p * 2.) / lw).min((h - p * 2.) / lh);
            let (ox, oy) = ((w - lw * k) / 2., (h - lh * k) / 2.);
            let vx = (-v.x / z).max(0.);
            let vy = (-v.y / z).max(0.);
            let fw = (lw - vx).min(vw / z);
            let fh = (lh - vy).min(vh / z);
            div()
                .id((self.eid(), "minimap"))
                .absolute()
                .bottom(px(10.))
                .right(px(12.))
                .w(px(w))
                .h(px(h))
                .rounded(px(theme.radius.control))
                .bg(c.surface.opacity(0.85))
                .shadow(elevation_with_ring(theme, 1, c.line))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        let Some(b) = this.canvas_bounds else { return };
                        let (cw, ch) = (f32::from(b.size.width), f32::from(b.size.height));
                        let (mx, my) = (cw - 12. - w, ch - 10. - h);
                        let local = (f32::from(event.position.x - b.origin.x) - mx, f32::from(event.position.y - b.origin.y) - my);
                        let (x, y) = ((local.0 - ox) / k, (local.1 - oy) / k);
                        this.touched = true;
                        let z = this.view.zoom;
                        this.view.x = cw / 2. - x * z;
                        this.view.y = ch / 2. - y * z;
                        cx.notify();
                    }),
                )
                .children(layout.outline.iter().map(|b| {
                    div()
                        .absolute()
                        .left(px(ox + b.x * k))
                        .top(px(oy + b.y * k))
                        .w(px((b.w * k).max(2.)))
                        .h(px((b.h * k).max(2.)))
                        .bg(c.line_strong.opacity(0.7))
                }))
                .child(
                    div()
                        .absolute()
                        .left(px(ox + vx * k - 1.))
                        .top(px(oy + vy * k - 1.))
                        .w(px((fw * k).max(6.) + 2.))
                        .h(px((fh * k).max(6.) + 2.))
                        .rounded(px(theme.radius.chip))
                        .border(px(1.5))
                        .border_color(c.accent),
                )
        });
        let pill = narrow.then(|| {
            div()
                .absolute()
                .bottom(px(10.))
                .right(px(10.))
                .h(sp(26.))
                .flex()
                .items_center()
                .gap(sp(6.))
                .rounded_full()
                .bg(c.surface)
                .shadow(elevation_with_ring(theme, 1, c.line))
                .pl(sp(8.))
                .pr(sp(2.))
                .child(percent(z, theme))
                .child(
                    IconButton::new((self.eid(), "fit-pill"), IconName::Scan)
                        .label("Fit to view")
                        .size(Size::Sm)
                        .round(true)
                        .w(sp(22.))
                        .h(sp(22.))
                        .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
                )
        });
        let theme = cx.theme();
        let c = &theme.color;
        let grid_color = c.line_strong.opacity(c.line_strong.a * 0.8);
        let height = self.canvas_height();
        let fullscreen = self.fullscreen;
        let entity = cx.entity().downgrade();
        let size = StyleRefinement::default().absolute().inset_0();
        div()
            .id((self.eid(), "canvas"))
            .relative()
            .overflow_hidden()
            .when(!fullscreen, |d| d.h(px(height)).flex_none())
            .when(fullscreen, |d| d.flex_1().min_h_0())
            .bg(c.panel)
            .cursor_grab()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.press = None))
            .on_scroll_wheel(cx.listener(Self::on_wheel))
            .child(
                canvas(
                    move |bounds, _, cx| {
                        entity
                            .update(cx, |this, cx| {
                                if this.canvas_bounds != Some(bounds) {
                                    this.canvas_bounds = Some(bounds);
                                    cx.notify();
                                }
                            })
                            .ok();
                    },
                    move |bounds, _, window, _| paint_grid_dots(bounds, grid_color, window),
                )
                .absolute()
                .inset_0(),
            )
            .children(groups_open)
            .child(edges_canvas)
            .child(self.flow_layer.clone().cached(size))
            .children(groups_closed)
            .children(nodes)
            .children(ports)
            .children(chips)
            .children(legend)
            .children(minimap)
            .children(pill)
            .into_any_element()
    }
}

/// The zoom percentage: mono 11 `fg-muted`, tabular, min 32 wide.
fn percent(zoom: f32, theme: &Theme) -> gpui::Div {
    div()
        .min_w(sp(32.))
        .flex()
        .justify_center()
        .font_family(theme.font.mono.clone())
        .text_size(px(theme.text.xs.size))
        .line_height(px(theme.text.xs.line_height))
        .text_color(theme.color.fg_muted)
        .font_features(tabular())
        .child(web_text(SharedString::from(format!("{}%", (zoom * 100.).round() as i32))))
}

/// Mono caps tracked by `tracking` em, `size` / `line` px at `zoom` (GPUI has no letter-spacing: one fixed cell per
/// glyph).
#[allow(clippy::too_many_arguments)]
fn caps_tracked(
    text: &str,
    size: f32,
    line: f32,
    zoom: f32,
    tracking: f32,
    weight: FontWeight,
    color: Hsla,
    theme: &Theme,
) -> gpui::Div {
    let (size, line) = (size * zoom, line * zoom);
    let upper = text.to_uppercase();
    let cell = size * (0.6 + tracking);
    let count = upper.chars().count();
    div()
        .relative()
        .flex_none()
        .w(px(cell * count as f32))
        .h(px(line))
        .font_family(theme.font.mono.clone())
        .text_size(px(size))
        .line_height(px(line))
        .font_weight(weight)
        .text_color(color)
        .whitespace_nowrap()
        .children(upper.chars().enumerate().filter(|(_, ch)| *ch != ' ').map(|(i, ch)| {
            div()
                .absolute()
                .top_0()
                .left(px(i as f32 * cell))
                .child(zoomed_web_text(SharedString::from(ch.to_string()), zoom))
        }))
}

/// A stroked polyline (canvas-local points), rounded at its corners, dashed when `dash` is set.
fn stroke_path(
    pts: &[(f32, f32)],
    dash: Option<(f32, f32)>,
    width: f32,
    corner: f32,
    origin: Point<Pixels>,
    phase: f32,
) -> Option<Path<Pixels>> {
    let options =
        StrokeOptions::default().with_line_width(width).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round);
    let mut b = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(options));
    match dash {
        Some((on, off)) => dash_into(&mut b, &flatten(pts, corner), origin, on, off, phase),
        None => {
            let (start, segs) = rounded(pts, corner)?;
            let at = |p: (f32, f32)| point(origin.x + px(p.0), origin.y + px(p.1));
            b.move_to(at(start));
            for seg in segs {
                match seg {
                    Seg::Line(to) => b.line_to(at(to)),
                    Seg::Quad { ctrl, to } => b.curve_to(at(to), at(ctrl)),
                }
            }
        }
    }
    b.build().ok()
}

/// The arrowhead (web marker `M0 0 L8 4 L0 8 Z`, `size` long, tip on the end point) as a fill path.
fn arrow_path(pts: &[(f32, f32)], size: f32, origin: Point<Pixels>) -> Option<Path<Pixels>> {
    let &tip = pts.last()?;
    let &from = pts.iter().rev().find(|p| **p != tip)?;
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let len = dx.hypot(dy);
    let (ux, uy) = (dx / len, dy / len);
    let at = |x: f32, y: f32| point(origin.x + px(x), origin.y + px(y));
    let base = (tip.0 - ux * size, tip.1 - uy * size);
    let half = size / 2.;
    let mut b = PathBuilder::fill();
    b.move_to(at(tip.0, tip.1));
    b.line_to(at(base.0 - uy * half, base.1 + ux * half));
    b.line_to(at(base.0 + uy * half, base.1 - ux * half));
    b.close();
    b.build().ok()
}

impl Focusable for Blueprint {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Blueprint {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.relayout();
        if !self.touched {
            self.view = self.fit_view();
        }
        let focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let header = self.header(window, cx);
        let canvas = self.canvas(focused, window, cx);
        let step_bar = self.step_bar(cx);
        let theme = cx.theme();
        let c = &theme.color;
        let radius = if self.fullscreen { 0. } else { theme.radius.card };
        let probe = crate::question::width_probe(cx.entity().downgrade(), |this: &mut Blueprint, width| {
            this.width = width;
            let narrow = width < BLUEPRINT_NARROW_BELOW;
            std::mem::replace(&mut this.narrow, narrow) != narrow
        });
        let card = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .rounded(px(radius))
            .bg(c.surface)
            .shadow(elevation_with_ring(theme, 1, c.line_soft))
            .font_family(theme.font.sans.clone())
            .text_color(c.fg)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(probe)
            .child(header)
            .child(canvas)
            .children(step_bar);
        if !self.fullscreen {
            return div().flex().flex_col().min_w_0().child(card);
        }
        // Full screen: the card over the whole window; a placeholder keeps its place in the page.
        let size = window.viewport_size();
        div().flex().flex_col().min_w_0().h(px(self.canvas_height())).child(deferred(
            anchored().position(point(px(0.), px(0.))).child(div().w(size.width).h(size.height).flex().flex_col().child(card.flex_1())),
        ))
    }
}

/// The animated current flow edge (dash `6 4`, `accent` 2.25, travelling 10 px per 0.8 s) and its glow: a small view
/// cached at the canvas size, so its frames re-render nothing else.
#[derive(Default, PartialEq)]
struct FlowLayer {
    edges: Vec<Vec<(f32, f32)>>,
    zoom: f32,
    animated: bool,
}

impl Render for FlowLayer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().size_full();
        if self.edges.is_empty() {
            return root.into_any_element();
        }
        let accent = cx.theme().color.accent;
        let (edges, z) = (Rc::new(self.edges.clone()), self.zoom);
        let layer = move |phase: f32| {
            let edges = edges.clone();
            canvas(
                move |bounds, _, _| {
                    let o = bounds.origin;
                    let mut out = Vec::new();
                    for pts in edges.iter() {
                        out.extend(stroke_path(pts, None, (2.25 + 6.) * z, CORNER * z, o, 0.).map(|p| (p, accent.opacity(0.175))));
                        out.extend(stroke_path(pts, Some((6. * z, 4. * z)), 2.25 * z, CORNER * z, o, phase).map(|p| (p, accent)));
                        out.extend(arrow_path(pts, 8. * z, o).map(|p| (p, accent)));
                    }
                    out
                },
                |_, paths, window, _| {
                    for (path, color) in paths {
                        window.paint_path(path, color);
                    }
                },
            )
            .absolute()
            .inset_0()
        };
        if !self.animated {
            return root.child(layer(0.)).into_any_element();
        }
        root.with_animation("bp-flow", Animation::new(FLOW_PERIOD).repeat(), move |this, t| this.child(layer(-10. * z * t)))
            .into_any_element()
    }
}

/// The web demo diagram (`DEMO_BLUEPRINT`): nodes, groups, edges.
#[cfg(test)]
pub(crate) fn demo() -> (Vec<BlueprintNode>, Vec<BlueprintGroup>, Vec<BlueprintEdge>) {
    use BlueprintKind::*;
    let groups = vec![
        BlueprintGroup::new("host", "Agent host"),
        BlueprintGroup::new("client", "Client app"),
        BlueprintGroup::new("renderer", "Renderer").parent("client"),
    ];
    let nodes = vec![
        BlueprintNode::new("model", "Model", Agent).detail("tool use").group("host"),
        BlueprintNode::new("sdk", "A2UI SDK", Service).detail("catalog").group("host"),
        BlueprintNode::new("tools", "Tool server", External).detail("MCP"),
        BlueprintNode::new("stream", "SSE stream", Stream).detail("JSONL"),
        BlueprintNode::new("processor", "Processor", Function).detail("messages").group("renderer"),
        BlueprintNode::new("registry", "Registry", Service).detail("by type").group("renderer"),
        BlueprintNode::new("data", "Data model", Store).detail("bindings").group("client"),
        BlueprintNode::new("views", "HorizonUI", Library).detail("67 views").group("client"),
    ];
    let edges = vec![
        BlueprintEdge::new("model", "sdk").label("emit()"),
        BlueprintEdge::new("sdk", "stream").label("JSONL"),
        BlueprintEdge::new("model", "tools").label("call").kind(BlueprintEdgeKind::Async),
        BlueprintEdge::new("stream", "processor").label("createSurface"),
        BlueprintEdge::new("processor", "registry").label("type"),
        BlueprintEdge::new("registry", "views").label("Question").kind(BlueprintEdgeKind::Dependency),
        BlueprintEdge::new("processor", "data").label("update"),
        BlueprintEdge::new("data", "stream").label("userAction").kind(BlueprintEdgeKind::Async),
    ];
    (nodes, groups, edges)
}
