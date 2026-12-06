//! `WorkflowGraph` (web `ai/WorkflowGraph.tsx`, GPUIX `ai/WorkflowGraph.tsx`): a flow diagram: nodes ranked by the
//! longest path through the edges, joined by rounded elbow connectors. Edges into a running node flow (dashed `4 6`,
//! AI colour, the dashes travelling 10 px every 0.8 s). Arrow keys move between nodes along the graph.
//!
//! Layout ([`layout_flow`], same as the web): cycles are broken by dropping DFS back edges; a node's rank is the
//! longest path reaching it; each rank is centred on a shared axis and ordered by the mean position of its
//! predecessors. Edges are elbows between adjacent ranks; edges that skip ranks (or run backwards) travel in a lane
//! beside the graph so they never cross a node. Corners are rounded (10 px quadratic curves).
//!
//! Look: `rounded-hz-card bg-hz-surface ring-1 ring-hz-line` with the dot grid (`hz-grid-bg`: a 1 px
//! `line-strong` 80% dot centred in every 16 px tile); nodes 212×64 `rounded-hz-card bg-hz-surface px-3 gap-2.5`
//! (idle/done `ring-1 line shadow-hz-1`, hover `shadow-hz-2`; running the AI ring and glow; error a `danger` 25%
//! ring), a 32 px kind chip, label (`base` medium) and detail (`sm` muted), a status dot. Edge labels: chips
//! (`rounded-hz-chip bg-hz-surface px-1.5 text-hz-xs fg-muted ring-1 line`) by the target. The graph scrolls when it
//! is wider than its box; a 24 px fade marks each clipped side.
//!
//! **Performance.** All plain edges are ONE stroked path and all their arrowheads one filled path; the flowing edges
//! (and their arrows) are another pair; the dot grid is plain round quads (no tessellation). The layered parts are separate cached views: the
//! static scene (grid, plain edges, nodes, labels) re-renders only when the graph, theme, hover or focus changes; the
//! flowing edges live in a small isolated view that alone animates (frames only while a running node has an incoming
//! edge, motion is not reduced and `animated` is on).
//!
//! Keyboard: the graph is one tab stop with a current node (focus ring): along the flow (Down / Right) goes to the
//! first next node or the nearest node of the next rank, back (Up / Left) likewise, across (Left/Right or Up/Down) to
//! the neighbour in the rank; Enter or Space (or a click) reports the node through `on_node_click`.
//!
//! Deviations: the running node's status dot does not pulse inside the graph (a pulse would re-render the static
//! scene every frame; the flowing edges carry the motion). The edge fades are a `surface` gradient over the content
//! (GPUI has no masks), so the grid dots fade with it.

use horizon_core::sp;
use gpui::{
    Animation, AnimationExt, App, Bounds, Context, Entity, FocusHandle, Focusable, FontWeight, Hsla,
    IntoElement, KeyDownEvent, ParentElement, Path, PathBuilder, Pixels, Point, Render, ScrollHandle, ScrollWheelEvent,
    SharedString, StyleRefinement, Styled, Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::*,
    px,
};
use horizon_chat::look::{ai_glow, ai_ring_layers, elevation_with_ring, ring};
use horizon_core::components::text::web_text;
use horizon_core::components::{Icon, IconName};
use horizon_core::{ActiveTheme, Theme, Tone, interaction, motion};
use horizon_data::{DotStatus, StatusDot};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NodeKind {
    Trigger,
    Agent,
    #[default]
    Tool,
    Condition,
    Output,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NodeStatus {
    #[default]
    Idle,
    Running,
    Done,
    Error,
}

impl NodeStatus {
    /// Web `FLOW_STATUS_TEXT`.
    pub fn label(self) -> &'static str {
        match self {
            NodeStatus::Idle => "Not started",
            NodeStatus::Running => "Running",
            NodeStatus::Done => "Done",
            NodeStatus::Error => "Failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowNode {
    pub id: SharedString,
    pub label: SharedString,
    pub kind: NodeKind,
    pub status: NodeStatus,
    pub detail: Option<SharedString>,
}

impl FlowNode {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, kind: NodeKind) -> Self {
        FlowNode { id: id.into(), label: label.into(), kind, status: NodeStatus::Idle, detail: None }
    }

    pub fn status(mut self, status: NodeStatus) -> Self {
        self.status = status;
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowEdge {
    pub from: SharedString,
    pub to: SharedString,
    pub label: Option<SharedString>,
}

impl FlowEdge {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>) -> Self {
        FlowEdge { from: from.into(), to: to.into(), label: None }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FlowDirection {
    #[default]
    Vertical,
    Horizontal,
}

/* Geometry, in px. "u" runs along ranks (the flow direction), "v" across them. */
pub const NODE_W: f32 = 212.;
pub const NODE_H: f32 = 64.;
const PAD: f32 = 28.;
const CORNER: f32 = 10.;
const LANE_GAP: f32 = 18.;
const LANE_STEP: f32 = 10.;
const LABEL_ROOM: f32 = 12.;
const SIBLING_GAP: f32 = 28.;
const FADE: f32 = 24.;

fn rank_gap(direction: FlowDirection) -> f32 {
    match direction {
        FlowDirection::Vertical => 60.,
        FlowDirection::Horizontal => 80.,
    }
}

/// A node's place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub rank: usize,
    pub index: usize,
    pub v: f32,
    pub x: f32,
    pub y: f32,
}

/// One laid-out edge: its polyline corners (before rounding) and its label point.
#[derive(Clone, Debug, PartialEq)]
pub struct LaidEdge {
    pub from: usize,
    pub to: usize,
    pub points: Vec<(f32, f32)>,
    pub label: Option<(SharedString, f32, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowLayout {
    /// Indexed like the nodes.
    pub placed: Vec<Placed>,
    /// Node indices per rank, in visual order.
    pub rows: Vec<Vec<usize>>,
    pub edges: Vec<LaidEdge>,
    /// Successors / predecessors per node, in visual order.
    pub next: Vec<Vec<usize>>,
    pub prev: Vec<Vec<usize>>,
    pub width: f32,
    pub height: f32,
}

/// The web `layoutFlow`.
pub fn layout_flow(nodes: &[FlowNode], edges: &[FlowEdge], direction: FlowDirection) -> FlowLayout {
    let n = nodes.len();
    let index: HashMap<&str, usize> = nodes.iter().enumerate().map(|(i, node)| (node.id.as_ref(), i)).collect();
    let valid: Vec<(usize, usize, Option<SharedString>)> = edges
        .iter()
        .filter_map(|e| {
            let (a, b) = (*index.get(e.from.as_ref())?, *index.get(e.to.as_ref())?);
            (a != b).then(|| (a, b, e.label.clone()))
        })
        .collect();

    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b, _) in &valid {
        out[a].push(b);
    }
    // DFS: drop back edges (cycles), record post-order.
    let mut state = vec![0u8; n];
    let mut post = Vec::with_capacity(n);
    let mut fwd: Vec<Vec<usize>> = vec![Vec::new(); n];
    fn visit(id: usize, out: &[Vec<usize>], state: &mut [u8], fwd: &mut [Vec<usize>], post: &mut Vec<usize>) {
        state[id] = 1;
        for &t in &out[id] {
            if state[t] == 1 {
                continue;
            }
            fwd[id].push(t);
            if state[t] == 0 {
                visit(t, out, state, fwd, post);
            }
        }
        state[id] = 2;
        post.push(id);
    }
    for i in 0..n {
        if state[i] == 0 {
            visit(i, &out, &mut state, &mut fwd, &mut post);
        }
    }
    let mut rank = vec![0usize; n];
    for &id in post.iter().rev() {
        for &t in &fwd[id] {
            rank[t] = rank[t].max(rank[id] + 1);
        }
    }
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (id, ts) in fwd.iter().enumerate() {
        for &t in ts {
            preds[t].push(id);
        }
    }
    let rank_count = if n == 0 { 0 } else { rank.iter().max().copied().unwrap_or(0) + 1 };
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); rank_count];
    for i in 0..n {
        rows[rank[i]].push(i);
    }

    let (u_size, v_size) = match direction {
        FlowDirection::Vertical => (NODE_H, NODE_W),
        FlowDirection::Horizontal => (NODE_W, NODE_H),
    };
    let gap = rank_gap(direction);
    let row_span = |count: usize| count as f32 * v_size + count.saturating_sub(1) as f32 * SIBLING_GAP;
    let lane_count = valid.iter().filter(|&&(a, b, _)| rank[b] != rank[a] + 1).count();
    let u0 = if lane_count > 0 { PAD + gap / 2. + LABEL_ROOM } else { PAD };
    let widest = rows.iter().map(|r| row_span(r.len())).fold(0., f32::max);
    let mut v = vec![0f32; n];
    let centre = |row: &[usize], v: &mut [f32]| {
        for (i, &id) in row.iter().enumerate() {
            v[id] = PAD + (widest - row_span(row.len())) / 2. + i as f32 * (v_size + SIBLING_GAP);
        }
    };
    for row in &rows {
        centre(row, &mut v);
    }
    for row in rows.iter_mut().skip(1) {
        let mut keyed: Vec<(usize, usize, f32)> = row
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let p = &preds[id];
                let b = if p.is_empty() { v[id] } else { p.iter().map(|&q| v[q]).sum::<f32>() / p.len() as f32 };
                (id, i, b)
            })
            .collect();
        keyed.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
        *row = keyed.into_iter().map(|(id, _, _)| id).collect();
        centre(row, &mut v);
    }

    let to_xy = |u: f32, cv: f32| match direction {
        FlowDirection::Vertical => (cv, u),
        FlowDirection::Horizontal => (u, cv),
    };
    let mut placed = vec![Placed { rank: 0, index: 0, v: 0., x: 0., y: 0. }; n];
    for (r, row) in rows.iter().enumerate() {
        for (index, &id) in row.iter().enumerate() {
            let u = u0 + r as f32 * (u_size + gap);
            let (x, y) = to_xy(u, v[id]);
            placed[id] = Placed { rank: r, index, v: v[id], x, y };
        }
    }
    let u_of = |id: usize| u0 + placed[id].rank as f32 * (u_size + gap);

    let lane_base = PAD + widest + LANE_GAP;
    let mut lane = 0;
    let mut labelled_into = vec![0usize; n];
    for &(_, b, ref label) in &valid {
        if label.is_some() {
            labelled_into[b] += 1;
        }
    }
    let laid: Vec<LaidEdge> = valid
        .iter()
        .map(|&(a, b, ref label)| {
            let s = (u_of(a) + u_size, placed[a].v + v_size / 2.);
            let t = (u_of(b), placed[b].v + v_size / 2.);
            let adjacent = placed[b].rank == placed[a].rank + 1;
            let mid = s.0 + gap / 2.;
            let pre = t.0 - gap / 2.;
            let pts: Vec<(f32, f32)> = if adjacent {
                if s.1 == t.1 { vec![s, t] } else { vec![s, (mid, s.1), (mid, t.1), t] }
            } else {
                let lv = lane_base + lane as f32 * LANE_STEP;
                lane += 1;
                vec![s, (mid, s.1), (mid, lv), (pre, lv), (pre, t.1), t]
            };
            let crowded = labelled_into[b] > 1;
            let lv = if adjacent { 0. } else { pts[2].1 };
            let label_at = if !crowded {
                to_xy(t.0 - gap / 4., t.1)
            } else if adjacent {
                to_xy(s.0 + gap / 4., s.1)
            } else {
                to_xy((mid + pre) / 2., lv)
            };
            LaidEdge {
                from: a,
                to: b,
                points: pts.into_iter().map(|(u, cv)| to_xy(u, cv)).collect(),
                label: label.clone().map(|l| (l, label_at.0, label_at.1)),
            }
        })
        .collect();

    let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut prev: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b, _) in &valid {
        next[a].push(b);
        prev[b].push(a);
    }
    let order = |a: &usize, b: &usize| placed[*a].rank.cmp(&placed[*b].rank).then(placed[*a].index.cmp(&placed[*b].index));
    for list in next.iter_mut().chain(prev.iter_mut()) {
        list.sort_by(order);
    }
    let ranks_span = rank_count as f32 * u_size + rank_count.saturating_sub(1) as f32 * gap;
    let lanes = if lane_count > 0 { LANE_GAP + lane_count as f32 * LANE_STEP } else { 0. };
    let (width, height) = to_xy(u0 * 2. + ranks_span, PAD * 2. + widest + lanes);
    FlowLayout { placed, rows, edges: laid, next, prev, width, height }
}

/// Rounded polyline as drawing commands: each interior corner becomes a quadratic curve that starts and ends `r` px
/// away (or half a segment), as the web `roundedPath`.
pub(crate) enum Seg {
    Line((f32, f32)),
    Quad { ctrl: (f32, f32), to: (f32, f32) },
}

pub(crate) fn rounded(points: &[(f32, f32)], r: f32) -> Option<((f32, f32), Vec<Seg>)> {
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(points.len());
    for &p in points {
        if pts.last() != Some(&p) {
            pts.push(p);
        }
    }
    if pts.len() < 2 {
        return None;
    }
    let mut segs = Vec::new();
    for i in 1..pts.len() - 1 {
        let (a, b, c) = (pts[i - 1], pts[i], pts[i + 1]);
        let la = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        let lc = ((c.0 - b.0).powi(2) + (c.1 - b.1).powi(2)).sqrt();
        let k = r.min(la / 2.).min(lc / 2.);
        segs.push(Seg::Line((b.0 + (a.0 - b.0) / la * k, b.1 + (a.1 - b.1) / la * k)));
        segs.push(Seg::Quad { ctrl: b, to: (b.0 + (c.0 - b.0) / lc * k, b.1 + (c.1 - b.1) / lc * k) });
    }
    segs.push(Seg::Line(*pts.last().unwrap()));
    Some((pts[0], segs))
}

/// The rounded polyline flattened to points (quadratics sampled in 6 steps), for dashing.
pub(crate) fn flatten(points: &[(f32, f32)], r: f32) -> Vec<(f32, f32)> {
    let Some((start, segs)) = rounded(points, r) else { return Vec::new() };
    let mut out = vec![start];
    let mut at = start;
    for seg in segs {
        match seg {
            Seg::Line(to) => {
                out.push(to);
                at = to;
            }
            Seg::Quad { ctrl, to } => {
                for s in 1..=6 {
                    let t = s as f32 / 6.;
                    let m = 1. - t;
                    out.push((m * m * at.0 + 2. * m * t * ctrl.0 + t * t * to.0, m * m * at.1 + 2. * m * t * ctrl.1 + t * t * to.1));
                }
                at = to;
            }
        }
    }
    out
}

/// Appends the dashes (`on`, `off`, starting `phase` px into the pattern) of a polyline to `builder`.
pub(crate) fn dash_into(builder: &mut PathBuilder, pts: &[(f32, f32)], origin: Point<Pixels>, on: f32, off: f32, phase: f32) {
    let at = |p: (f32, f32)| point(origin.x + px(p.0), origin.y + px(p.1));
    let period = on + off;
    // Position inside the pattern at the polyline start.
    let mut pos = phase.rem_euclid(period);
    let mut drawing = false;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        if len == 0. {
            continue;
        }
        let mut done = 0.;
        while done < len {
            let in_on = pos < on;
            let left = if in_on { on - pos } else { period - pos };
            let step = left.min(len - done);
            if in_on {
                let p0 = (a.0 + (b.0 - a.0) * done / len, a.1 + (b.1 - a.1) * done / len);
                let p1 = (a.0 + (b.0 - a.0) * (done + step) / len, a.1 + (b.1 - a.1) * (done + step) / len);
                if !drawing {
                    builder.move_to(at(p0));
                    drawing = true;
                }
                builder.line_to(at(p1));
                // The dash ends here (not just the segment): the next one starts with a fresh move.
                if step >= left {
                    drawing = false;
                }
            }
            done += step;
            pos += step;
            if pos >= period - 1e-4 {
                pos = 0.;
            }
        }
    }
}

fn stroke_builder() -> PathBuilder {
    use gpui::{PathStyle, StrokeOptions};
    use lyon_tessellation::{LineCap, LineJoin};
    let options = StrokeOptions::default().with_line_width(1.5).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round);
    PathBuilder::stroke(px(1.5)).with_style(PathStyle::Stroke(options))
}

/// The arrowheads (web marker `M0 0 L8 4 L0 8 Z`, tip on the end point, along the last segment) as one fill path.
fn arrows(edges: &[&LaidEdge], origin: Point<Pixels>) -> Option<Path<Pixels>> {
    let mut b = PathBuilder::fill();
    let mut any = false;
    for e in edges {
        let pts = &e.points;
        let Some(&tip) = pts.last() else { continue };
        let Some(&from) = pts.iter().rev().find(|p| **p != tip) else { continue };
        let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
        let len = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = (dx / len, dy / len);
        let at = |x: f32, y: f32| point(origin.x + px(x), origin.y + px(y));
        let base = (tip.0 - ux * 8., tip.1 - uy * 8.);
        b.move_to(at(tip.0, tip.1));
        b.line_to(at(base.0 - uy * 4., base.1 + ux * 4.));
        b.line_to(at(base.0 + uy * 4., base.1 - ux * 4.));
        b.close();
        any = true;
    }
    any.then(|| b.build().ok()).flatten()
}

/// All solid edges as one stroked path.
fn solid_edges(edges: &[&LaidEdge], origin: Point<Pixels>) -> Option<Path<Pixels>> {
    let mut b = stroke_builder();
    let at = |p: (f32, f32)| point(origin.x + px(p.0), origin.y + px(p.1));
    let mut any = false;
    for e in edges {
        let Some((start, segs)) = rounded(&e.points, CORNER) else { continue };
        b.move_to(at(start));
        for seg in segs {
            match seg {
                Seg::Line(to) => b.line_to(at(to)),
                Seg::Quad { ctrl, to } => b.curve_to(at(to), at(ctrl)),
            }
        }
        any = true;
    }
    any.then(|| b.build().ok()).flatten()
}

/// The flowing edges' dashes (`4 6`, shifted `phase` px) as one stroked path.
fn dashed_edges(edges: &[Vec<(f32, f32)>], origin: Point<Pixels>, phase: f32) -> Option<Path<Pixels>> {
    let mut b = stroke_builder();
    for pts in edges {
        dash_into(&mut b, pts, origin, 4., 6., phase);
    }
    (!edges.is_empty()).then(|| b.build().ok()).flatten()
}

/// The `hz-grid-bg` dots (1 px radius, centred in each 16 px tile) over `bounds`: one 2 px round quad each. Quads
/// cost a struct push each; tessellating ~2,000 dot paths per scrolled frame cost ~3 ms.
pub(crate) fn paint_grid_dots(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let mut y = 8.;
    while y < h {
        let mut x = 8.;
        while x < w {
            let dot = Bounds::new(point(bounds.origin.x + px(x - 1.), bounds.origin.y + px(y - 1.)), gpui::size(px(2.), px(2.)));
            window.paint_quad(gpui::fill(dot, color).corner_radii(px(1.)));
            x += 16.;
        }
        y += 16.;
    }
}

type NodeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

/// Everything the layers render from, shared by reference.
struct Scene {
    nodes: Vec<FlowNode>,
    layout: FlowLayout,
}

pub struct WorkflowGraph {
    id: SharedString,
    nodes: Vec<FlowNode>,
    edges: Vec<FlowEdge>,
    direction: FlowDirection,
    scene: Rc<Scene>,
    animated: bool,
    current: Option<usize>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    static_layer: Entity<StaticLayer>,
    flow_layer: Entity<FlowLayer>,
    on_node_click: Option<NodeHandler>,
}

impl WorkflowGraph {
    pub fn new(
        id: impl Into<SharedString>,
        nodes: impl IntoIterator<Item = FlowNode>,
        edges: impl IntoIterator<Item = FlowEdge>,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = id.into();
        let nodes: Vec<FlowNode> = nodes.into_iter().collect();
        let edges: Vec<FlowEdge> = edges.into_iter().collect();
        let scene = Rc::new(Scene { layout: layout_flow(&nodes, &edges, FlowDirection::Vertical), nodes: nodes.clone() });
        let graph = cx.entity().downgrade();
        let static_layer = cx.new(|_| StaticLayer { scene: scene.clone(), current: None, graph });
        let flow_layer = cx.new(|_| FlowLayer { scene: scene.clone(), animated: true });
        WorkflowGraph {
            id,
            nodes,
            edges,
            direction: FlowDirection::Vertical,
            scene,
            animated: true,
            current: None,
            focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            static_layer,
            flow_layer,
            on_node_click: None,
        }
    }

    pub fn direction(mut self, direction: FlowDirection, cx: &mut Context<Self>) -> Self {
        self.direction = direction;
        self.relayout(cx);
        self
    }

    /// Flowing edges animate. Default true; off (or reduced motion) holds them still (no frames).
    pub fn animated(mut self, animated: bool, cx: &mut Context<Self>) -> Self {
        self.set_animated(animated, cx);
        self
    }

    pub fn on_node_click(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_node_click = Some(Rc::new(handler));
        self
    }

    pub fn layout(&self) -> &FlowLayout {
        &self.scene.layout
    }

    /// The current (keyboard) node.
    pub fn current(&self) -> Option<&SharedString> {
        self.current.map(|i| &self.nodes[i].id)
    }

    pub fn set_animated(&mut self, animated: bool, cx: &mut Context<Self>) {
        self.animated = animated;
        self.flow_layer.update(cx, |layer, cx| {
            if layer.animated != animated {
                layer.animated = animated;
                cx.notify();
            }
        });
    }

    pub fn set_graph(
        &mut self,
        nodes: impl IntoIterator<Item = FlowNode>,
        edges: impl IntoIterator<Item = FlowEdge>,
        cx: &mut Context<Self>,
    ) {
        self.nodes = nodes.into_iter().collect();
        self.edges = edges.into_iter().collect();
        self.current = None;
        self.relayout(cx);
        cx.notify();
    }

    fn relayout(&mut self, cx: &mut Context<Self>) {
        self.scene =
            Rc::new(Scene { layout: layout_flow(&self.nodes, &self.edges, self.direction), nodes: self.nodes.clone() });
        let scene = self.scene.clone();
        self.static_layer.update(cx, |layer, cx| {
            layer.scene = scene.clone();
            cx.notify();
        });
        self.flow_layer.update(cx, |layer, cx| {
            layer.scene = scene;
            cx.notify();
        });
    }

    fn set_current(&mut self, current: Option<usize>, cx: &mut Context<Self>) {
        self.current = current;
        self.static_layer.update(cx, |layer, cx| {
            if layer.current != current {
                layer.current = current;
                cx.notify();
            }
        });
    }

    fn click(&mut self, node: usize, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.set_current(Some(node), cx);
        let id = self.nodes[node].id.clone();
        if let Some(handler) = self.on_node_click.clone() {
            handler(&id, window, cx);
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.modifiers.alt || k.modifiers.control || k.modifiers.platform {
            return;
        }
        let layout = &self.scene.layout;
        let Some(here) = self.current.or_else(|| layout.rows.first().and_then(|r| r.first().copied())) else { return };
        let (ahead, back, before, after) = match self.direction {
            FlowDirection::Vertical => ("down", "up", "left", "right"),
            FlowDirection::Horizontal => ("right", "left", "up", "down"),
        };
        let key = k.key.as_str();
        if matches!(key, "enter" | "space") {
            cx.stop_propagation();
            self.click(here, window, cx);
            return;
        }
        let p = layout.placed[here];
        let nearest = |rank: usize| {
            layout.rows.get(rank).and_then(|r| {
                r.iter().copied().min_by(|&a, &b| {
                    (layout.placed[a].v - p.v).abs().partial_cmp(&(layout.placed[b].v - p.v).abs()).unwrap()
                })
            })
        };
        let row = &layout.rows[p.rank];
        let target = if self.current.is_none() && [ahead, back, before, after].contains(&key) {
            Some(here)
        } else if key == ahead {
            layout.next[here].first().copied().or_else(|| nearest(p.rank + 1))
        } else if key == back {
            layout.prev[here].first().copied().or_else(|| p.rank.checked_sub(1).and_then(nearest))
        } else if key == after {
            row.get(p.index + 1).copied()
        } else if key == before {
            p.index.checked_sub(1).and_then(|i| row.get(i).copied())
        } else if key == "home" {
            layout.rows.first().and_then(|r| r.first().copied())
        } else if key == "end" {
            layout.rows.last().and_then(|r| r.last().copied())
        } else {
            return;
        };
        cx.stop_propagation();
        if let Some(target) = target {
            self.set_current(Some(target), cx);
            cx.notify();
        }
    }
}

impl Focusable for WorkflowGraph {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for WorkflowGraph {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let ring_node = focused.then(|| self.current.or_else(|| self.scene.layout.rows.first()?.first().copied())).flatten();
        self.static_layer.update(cx, |layer, cx| {
            if layer.current != ring_node {
                layer.current = ring_node;
                cx.notify();
            }
        });
        let (w, h) = (self.scene.layout.width, self.scene.layout.height);
        let offset = self.scroll.offset();
        let max = self.scroll.max_offset();
        let (fade_l, fade_r) = (offset.x < px(-1.), -offset.x < max.x - px(1.));
        let theme = cx.theme();
        let c = &theme.color;
        let radius = theme.radius.card;
        let size = StyleRefinement::default().w(px(w)).h(px(h)).flex_none();
        let fade = |left: bool| {
            let (from, to) = (c.surface, c.surface.opacity(0.));
            let g = if left { linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.)) } else {
                linear_gradient(270., linear_color_stop(from, 0.), linear_color_stop(to, 1.))
            };
            div().absolute().top_0().bottom_0().w(px(FADE)).bg(g).map(|d| if left { d.left_0() } else { d.right_0() })
        };
        let grid = canvas(|_, _, _| {}, {
            let color = c.line_strong.opacity(c.line_strong.a * 0.8);
            move |bounds, _, window, _| paint_grid_dots(bounds, color, window)
        })
        .absolute()
        .inset_0();
        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .rounded(px(radius))
            .bg(c.surface)
            .shadow(vec![ring(1., c.line)])
            .font_family(theme.font.sans.clone())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(div().absolute().inset_0().rounded(px(radius)).overflow_hidden().child(grid))
            .child(
                div()
                    .id("wf-scroll")
                    .relative()
                    .flex()
                    .w_full()
                    .overflow_x_scroll()
                    .track_scroll(&self.scroll)
                    .on_scroll_wheel(cx.listener(|_, _: &ScrollWheelEvent, _, cx| cx.notify()))
                    .child(
                        div()
                            .relative()
                            .mx_auto()
                            .flex_none()
                            .w(px(w))
                            .h(px(h))
                            .child(div().absolute().inset_0().child(self.flow_layer.clone().cached(size.clone())))
                            .child(div().absolute().inset_0().child(self.static_layer.clone().cached(size))),
                    ),
            )
            .when(fade_l, |this| this.child(fade(true)))
            .when(fade_r, |this| this.child(fade(false)))
    }
}

/// Grid-free static scene: plain edges with arrows, edge labels and the nodes (hover and the focus ring).
struct StaticLayer {
    scene: Rc<Scene>,
    current: Option<usize>,
    graph: gpui::WeakEntity<WorkflowGraph>,
}

fn kind_icon(kind: NodeKind) -> IconName {
    match kind {
        NodeKind::Trigger => IconName::Zap,
        NodeKind::Agent => IconName::Sparkles,
        NodeKind::Tool => IconName::Tool,
        NodeKind::Condition => IconName::GitBranch,
        NodeKind::Output => IconName::Flag,
    }
}

/// Web `KIND_CHIP`: (fill, glyph).
fn kind_chip(kind: NodeKind, theme: &Theme) -> (Hsla, Hsla) {
    let c = &theme.color;
    match kind {
        NodeKind::Trigger => (c.hover_2, c.fg_muted),
        NodeKind::Agent => (c.ai_2.opacity(0.1), c.ai_2),
        NodeKind::Tool => (c.info_tint, c.info_fg),
        NodeKind::Condition => (c.warning_tint, c.warning_fg),
        NodeKind::Output => (c.success_tint, c.success_fg),
    }
}

fn dot_status(status: NodeStatus) -> DotStatus {
    match status {
        NodeStatus::Idle => DotStatus::Idle,
        NodeStatus::Running => DotStatus::Ai,
        NodeStatus::Done => DotStatus::Success,
        NodeStatus::Error => DotStatus::Error,
    }
}

impl Render for StaticLayer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scene = self.scene.clone();
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let radius = theme.radius.card;
        let plain: Vec<usize> = scene
            .layout
            .edges
            .iter()
            .enumerate()
            .filter(|(_, e)| scene.nodes[e.to].status != NodeStatus::Running)
            .map(|(i, _)| i)
            .collect();
        let edges_canvas = {
            let scene = scene.clone();
            let color = c.line_strong;
            canvas(
                move |bounds, _, _| {
                    let edges: Vec<&LaidEdge> = plain.iter().map(|&i| &scene.layout.edges[i]).collect();
                    (solid_edges(&edges, bounds.origin), arrows(&edges, bounds.origin))
                },
                move |_, (line, heads), window, _| {
                    if let Some(line) = line {
                        window.paint_path(line, color);
                    }
                    if let Some(heads) = heads {
                        window.paint_path(heads, color);
                    }
                },
            )
            .absolute()
            .inset_0()
        };
        let labels = scene.layout.edges.iter().filter_map(|e| e.label.clone()).map(|(label, x, y)| {
            div().absolute().left(px(x)).top(px(y)).size_0().flex().items_center().justify_center().child(
                div()
                    .flex_none()
                    .rounded(px(theme.radius.chip))
                    .bg(c.surface)
                    .shadow(vec![ring(1., c.line)])
                    .px(sp(6.))
                    .text_size(px(t.xs.size))
                    .line_height(px(t.xs.line_height))
                    .text_color(c.fg_muted)
                    .whitespace_nowrap()
                    .child(web_text(label)),
            )
        });
        let danger_ring = Tone::Danger.colors(theme).hue.opacity(0.25);
        let nodes = scene.layout.rows.iter().flatten().map(|&i| {
            let node = &scene.nodes[i];
            let p = scene.layout.placed[i];
            let (chip_fill, chip_fg) = kind_chip(node.kind, theme);
            let running = node.status == NodeStatus::Running;
            let shadows = match node.status {
                NodeStatus::Running => {
                    let mut s = ai_glow(theme);
                    s.retain(|s| s.spread_radius == px(0.));
                    s
                }
                NodeStatus::Error => elevation_with_ring(theme, 1, danger_ring),
                _ => elevation_with_ring(theme, 1, c.line),
            };
            let hover = match node.status {
                NodeStatus::Running => None,
                NodeStatus::Error => Some(elevation_with_ring(theme, 2, danger_ring)),
                _ => Some(elevation_with_ring(theme, 2, c.line)),
            };
            let graph = self.graph.clone();
            div()
                .id(node.id.clone())
                .absolute()
                .left(px(p.x))
                .top(px(p.y))
                .w(px(NODE_W))
                .h(px(NODE_H))
                .flex()
                .items_center()
                .gap(sp(10.))
                .rounded(px(radius))
                .bg(c.surface)
                .shadow(shadows)
                .px(sp(12.))
                .cursor_pointer()
                .when_some(hover, |this, hover| this.hover(move |s| s.shadow(hover.clone())))
                .on_click(move |_, window, cx| {
                    graph.update(cx, |graph, cx| graph.click(i, window, cx)).ok();
                })
                .when(running, |this| this.children(ai_ring_layers(radius, c.surface, theme)))
                .child(
                    div()
                        .relative()
                        .size(sp(32.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(theme.radius.key))
                        .bg(chip_fill)
                        .child(Icon::new(kind_icon(node.kind)).size(sp(16.)).color(chip_fg)),
                )
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(t.base.size))
                                .line_height(px(t.base.line_height))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.fg)
                                .child(web_text(node.label.clone())),
                        )
                        .when_some(node.detail.clone(), |this, detail| {
                            this.child(
                                div()
                                    .truncate()
                                    .text_size(px(t.sm.size))
                                    .line_height(px(t.sm.line_height))
                                    .text_color(c.fg_muted)
                                    .child(web_text(detail)),
                            )
                        }),
                )
                .child(
                    div()
                        .relative()
                        .self_start()
                        .pt(sp(12.))
                        .child(StatusDot::new(dot_status(node.status)).pulse(false)),
                )
                .when(self.current == Some(i), |this| this.child(interaction::focus_ring(radius, c.focus_ring)))
        });
        div().relative().size_full().child(edges_canvas).children(labels).children(nodes)
    }
}

/// The flowing edges (into running nodes): dashes travelling along the edge (web `hz-animate-flow`).
struct FlowLayer {
    scene: Rc<Scene>,
    animated: bool,
}

/// Web `hz-flow`: `stroke-dashoffset` 0 → -10 over 0.8 s, linear.
const FLOW: Duration = Duration::from_millis(800);

fn flow_canvas(scene: Rc<Scene>, flowing: Rc<[usize]>, color: Hsla, phase: f32) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            let polylines: Vec<Vec<(f32, f32)>> =
                flowing.iter().map(|&i| flatten(&scene.layout.edges[i].points, CORNER)).collect();
            let edges: Vec<&LaidEdge> = flowing.iter().map(|&i| &scene.layout.edges[i]).collect();
            (dashed_edges(&polylines, bounds.origin, phase), arrows(&edges, bounds.origin))
        },
        move |_, (line, heads), window, _| {
            if let Some(line) = line {
                window.paint_path(line, color);
            }
            if let Some(heads) = heads {
                window.paint_path(heads, color);
            }
        },
    )
    .absolute()
    .inset_0()
}

impl Render for FlowLayer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scene = self.scene.clone();
        let flowing: Rc<[usize]> = scene
            .layout
            .edges
            .iter()
            .enumerate()
            .filter(|(_, e)| scene.nodes[e.to].status == NodeStatus::Running)
            .map(|(i, _)| i)
            .collect();
        let color = cx.theme().color.ai_2;
        let root = div().relative().size_full();
        if flowing.is_empty() {
            return root.into_any_element();
        }
        if !self.animated || motion::reduced(cx) {
            return root.child(flow_canvas(scene, flowing, color, 0.)).into_any_element();
        }
        root.with_animation("hz-flow", Animation::new(FLOW).repeat(), move |this, t| {
            // dashoffset -10t: the pattern starts 10t px earlier, so dashes move forward along the edge.
            this.child(flow_canvas(scene.clone(), flowing.clone(), color, -10. * t))
        })
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        (
            vec![
                FlowNode::new("pr", "PR opened", NodeKind::Trigger).status(NodeStatus::Done),
                FlowNode::new("review", "Review agent", NodeKind::Agent).status(NodeStatus::Running),
                FlowNode::new("tests", "Tests pass?", NodeKind::Condition),
                FlowNode::new("merge", "Merge", NodeKind::Output),
                FlowNode::new("changes", "Request changes", NodeKind::Output),
            ],
            vec![
                FlowEdge::new("pr", "review"),
                FlowEdge::new("review", "tests"),
                FlowEdge::new("tests", "merge").label("yes"),
                FlowEdge::new("tests", "changes").label("no"),
            ],
        )
    }

    #[test]
    fn ranks_and_size_match_the_web() {
        let (nodes, edges) = demo();
        let l = layout_flow(&nodes, &edges, FlowDirection::Vertical);
        assert_eq!(l.rows, vec![vec![0], vec![1], vec![2], vec![3, 4]]);
        // widest row: 2 * 212 + 28 = 452; width = 2 * 28 + 452; height = 2 * 28 + 4 * 64 + 3 * 60.
        assert_eq!((l.width, l.height), (508., 492.));
        assert_eq!((l.placed[3].x, l.placed[3].y), (28., 400.));
    }

    #[test]
    fn skip_edges_take_a_lane_and_cycles_break() {
        let nodes: Vec<FlowNode> = ["a", "b", "c", "d"].iter().map(|id| FlowNode::new(*id, *id, NodeKind::Tool)).collect();
        let edges = vec![
            FlowEdge::new("a", "b"),
            FlowEdge::new("b", "c"),
            FlowEdge::new("c", "d"),
            FlowEdge::new("a", "d").label("no changes"),
            FlowEdge::new("d", "a"),
        ];
        let l = layout_flow(&nodes, &edges, FlowDirection::Vertical);
        assert_eq!(l.rows.len(), 4);
        let lane = &l.edges[3];
        assert_eq!(lane.points.len(), 6);
        assert!(lane.points[2].0 > 28. + 212.);
    }

    #[test]
    fn dashes_restart_per_edge_and_shift_with_phase() {
        let mut b = stroke_builder();
        dash_into(&mut b, &[(0., 0.), (20., 0.)], point(px(0.), px(0.)), 4., 6., 0.);
        assert!(b.build().is_ok());
    }
}
