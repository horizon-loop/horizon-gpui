//! Blueprint's layout (web `ai/blueprintLayout.ts`, followed exactly so every runtime draws the same diagram): one
//! level of a nested diagram, laid out as layered blocks.
//!
//! The open level (the whole diagram, or one group) is laid out along a base direction: left to right on a wide
//! canvas, top to bottom on a narrow one. Each group inside it is a block laid out the other way, and so on down, so
//! groups stay compact. Within a level, items (nodes and blocks) are ranked by the longest path through the edges
//! between them (cycles broken at DFS back edges), and each item is moved across the flow to line up with the nodes
//! that point at it, so most edges run straight. Edges that leave the open level end at ports: "from X" before the
//! level, "to Y" after it.

use crate::blueprint::{BlueprintEdge, BlueprintEdgeKind, BlueprintGroup, BlueprintNode};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    H,
    V,
}

impl Dir {
    fn flip(self) -> Dir {
        match self {
            Dir::H => Dir::V,
            Dir::V => Dir::H,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortDir {
    In,
    Out,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaidNode {
    pub vid: String,
    pub rect: Rect,
    /// Index into the diagram's nodes.
    pub node: usize,
}

/// `count` is everything inside (nodes and groups, the label's number); `nodes` the nodes alone.
#[derive(Clone, Debug, PartialEq)]
pub struct LaidGroup {
    pub vid: String,
    pub rect: Rect,
    /// Index into the diagram's groups.
    pub group: usize,
    pub depth: usize,
    pub count: usize,
    pub nodes: usize,
    pub collapsed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaidPort {
    pub vid: String,
    pub rect: Rect,
    pub dir: PortDir,
    pub label: String,
}

/// One drawn edge, which may stand for several edges between collapsed groups.
#[derive(Clone, Debug, PartialEq)]
pub struct LaidEdge {
    /// `<from vid>><to vid>`.
    pub key: String,
    pub from: String,
    pub to: String,
    /// The orthogonal route's corners (rounded when drawn, [`CORNER`]).
    pub points: Vec<(f32, f32)>,
    pub label: Option<(f32, f32, String)>,
    pub kind: BlueprintEdgeKind,
    /// Indices into the diagram's edges.
    pub members: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlueprintLayout {
    pub nodes: Vec<LaidNode>,
    pub groups: Vec<LaidGroup>,
    pub ports: Vec<LaidPort>,
    pub edges: Vec<LaidEdge>,
    /// Boxes of the open level's top items, for the minimap.
    pub outline: Vec<Rect>,
    pub width: f32,
    pub height: f32,
    /// The drawn item each node is part of at this level (absent: outside the open level).
    inside: HashMap<String, String>,
    port_vids: HashSet<String>,
}

impl BlueprintLayout {
    /// The drawn item standing for a node at this level: itself, a collapsed group, a port, or `None` when hidden.
    pub fn visual_of(&self, node_id: &str, from: bool) -> Option<String> {
        if let Some(vid) = self.inside.get(node_id) {
            return Some(vid.clone());
        }
        let port = format!("p:{}:{node_id}", if from { "in" } else { "out" });
        self.port_vids.contains(&port).then_some(port)
    }

    /// The box of a drawn item.
    pub fn rect_of(&self, vid: &str) -> Option<Rect> {
        self.nodes
            .iter()
            .find(|n| n.vid == vid)
            .map(|n| n.rect)
            .or_else(|| self.groups.iter().find(|g| g.vid == vid).map(|g| g.rect))
            .or_else(|| self.ports.iter().find(|p| p.vid == vid).map(|p| p.rect))
    }
}

pub const NODE_MIN_W: f32 = 124.;
pub const NODE_H: f32 = 52.;
/// Rounded corners of the edges.
pub const CORNER: f32 = 8.;
const CROSS_GAP: f32 = 20.;
/// How far apart an edge and its reverse twin run.
const TWIN_GAP: f32 = 10.;
const PAD_TOP: f32 = 34.;
const PAD_SIDE: f32 = 12.;
const PAD_BOTTOM: f32 = 12.;
const PORT_H: f32 = 26.;

fn gap(dir: Dir) -> f32 {
    match dir {
        Dir::H => 40.,
        Dir::V => 44.,
    }
}

fn chars(text: &str) -> f32 {
    text.encode_utf16().count() as f32
}

/// A node is as wide as its text needs (13px label, 11px mono detail), plus its kind chip (28 + 9 gap) and 10px sides;
/// 124 to 200px.
fn card_width(label: &str, detail: &str, chip: bool) -> f32 {
    let text = (chars(label) * 7.3).max(chars(detail) * 6.6) + 20. + if chip { 37. } else { 18. };
    text.ceil().clamp(NODE_MIN_W, 200.)
}

/// Edge chips are 11px text with 6px padding; Inter averages about 6px a character at that size.
pub fn chip_width(text: &str) -> f32 {
    (chars(text) * 6. + 12.).ceil()
}

fn port_width(label: &str, icon: bool) -> f32 {
    (chars(label) * 6. + 22. + if icon { 16. } else { 0. }).ceil()
}

struct Item {
    vid: String,
    w: f32,
    h: f32,
    block: Option<Block>,
}

struct Block {
    w: f32,
    h: f32,
    /// Every drawn box inside, relative to the block, in insertion order.
    boxes: Vec<(String, Rect)>,
    /// The block's own items and their positions (vid, x, y, w, h).
    items: Vec<(String, f32, f32)>,
}

struct Drawn {
    from: String,
    to: String,
    members: Vec<usize>,
}

struct Ctx<'a> {
    nodes: &'a [BlueprintNode],
    groups: &'a [BlueprintGroup],
    edges: &'a [BlueprintEdge],
    level: &'a str,
    narrow: bool,
    group_index: HashMap<&'a str, usize>,
    ports: Vec<(String, PortDir, String)>,
    drawn: Vec<Drawn>,
}

impl<'a> Ctx<'a> {
    fn parent_of(&self, gid: &str) -> &'a str {
        match self.group_index.get(gid) {
            Some(&i) => self.groups[i].parent.as_deref().unwrap_or(""),
            None => "",
        }
    }

    fn container_of(&self, n: &'a BlueprintNode) -> &'a str {
        match n.group.as_deref() {
            Some(g) if self.group_index.contains_key(g) => g,
            _ => "",
        }
    }

    /// Whether container `c` sits at or below `ancestor` ("" is the root).
    fn within(&self, c: &str, ancestor: &str) -> bool {
        let mut cur = c;
        for _ in 0..64 {
            if cur == ancestor {
                return true;
            }
            if cur.is_empty() {
                return false;
            }
            cur = self.parent_of(cur);
        }
        false
    }

    fn depth_of(&self, gid: &str) -> usize {
        let mut d = 0;
        let mut cur = gid;
        while !cur.is_empty() && d < 64 {
            d += 1;
            cur = self.parent_of(cur);
        }
        d
    }

    /// On a narrow canvas the overview shows its groups closed; opening one shows its insides.
    fn collapsed(&self, gid: &str) -> bool {
        self.narrow && self.level.is_empty() && self.parent_of(gid).is_empty()
    }

    /// The drawn item a node is part of at this level, or `None` when it is outside the open level.
    fn inside(&self, node: usize) -> Option<String> {
        let n = &self.nodes[node];
        if !self.within(self.container_of(n), self.level) {
            return None;
        }
        let mut vid = format!("n:{}", n.id);
        let mut cur = self.container_of(n);
        while cur != self.level && !cur.is_empty() {
            if self.collapsed(cur) {
                vid = format!("g:{cur}");
            }
            cur = self.parent_of(cur);
        }
        Some(vid)
    }

    fn label_of(&self, members: &[usize]) -> Option<&'a str> {
        members.iter().find_map(|&m| self.edges[m].label.as_deref())
    }

    fn layout_container(&self, cid: &str, dir: Dir) -> Block {
        let mut items: Vec<Item> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut push = |items: &mut Vec<Item>, item: Item| {
            if seen.insert(item.vid.clone()) {
                items.push(item);
            }
        };
        if cid == self.level {
            for (vid, d, label) in &self.ports {
                if *d == PortDir::In {
                    push(&mut items, Item { vid: vid.clone(), w: port_width(label, true), h: PORT_H, block: None });
                }
            }
        }
        for n in self.nodes {
            let c = self.container_of(n);
            if !self.within(c, cid) {
                continue;
            }
            if c == cid {
                let item = Item {
                    vid: format!("n:{}", n.id),
                    w: card_width(&n.label, n.detail.as_deref().unwrap_or(""), true),
                    h: NODE_H,
                    block: None,
                };
                push(&mut items, item);
                continue;
            }
            // The child group of `cid` that holds this node.
            let mut child = c;
            while self.parent_of(child) != cid {
                child = self.parent_of(child);
            }
            let vid = format!("g:{child}");
            if items.iter().any(|i| i.vid == vid) {
                continue;
            }
            if self.collapsed(child) {
                let label = &self.groups[self.group_index[child]].label;
                push(&mut items, Item { vid, w: card_width(label, "00 nodes", false), h: NODE_H, block: None });
            } else {
                let inner = self.layout_container(child, dir.flip());
                let (w, h) = (inner.w + PAD_SIDE * 2., inner.h + PAD_TOP + PAD_BOTTOM);
                push(&mut items, Item { vid, w, h, block: Some(inner) });
            }
        }
        for g in self.groups {
            // Empty groups still show, after the rest.
            let vid = format!("g:{}", g.id);
            if self.parent_of(&g.id) == cid && g.parent.as_deref() != Some(g.id.as_ref()) && !items.iter().any(|i| i.vid == vid) {
                let item = if self.collapsed(&g.id) {
                    Item { vid, w: card_width(&g.label, "", false), h: NODE_H, block: None }
                } else {
                    let inner = self.layout_container(&g.id, dir.flip());
                    let w = (inner.w + PAD_SIDE * 2.).max(NODE_MIN_W);
                    let h = inner.h + PAD_TOP + PAD_BOTTOM;
                    Item { vid, w, h, block: Some(inner) }
                };
                push(&mut items, item);
            }
        }
        if cid == self.level {
            for (vid, d, label) in &self.ports {
                if *d == PortDir::Out {
                    push(&mut items, Item { vid: vid.clone(), w: port_width(label, false), h: PORT_H, block: None });
                }
            }
        }

        // Which item holds a drawn item; its box inside that item (relative).
        let mut holder: HashMap<String, usize> = HashMap::new();
        let mut rel: HashMap<String, Rect> = HashMap::new();
        for (i, it) in items.iter().enumerate() {
            holder.insert(it.vid.clone(), i);
            rel.insert(it.vid.clone(), Rect { x: 0., y: 0., w: it.w, h: it.h });
            if let Some(block) = &it.block {
                for (vid, b) in &block.boxes {
                    holder.insert(vid.clone(), i);
                    rel.insert(vid.clone(), Rect { x: b.x + PAD_SIDE, y: b.y + PAD_TOP, ..*b });
                }
            }
        }
        // Edges between different items of this container: (drawn index, a, b).
        let local: Vec<(usize, usize, usize)> = self
            .drawn
            .iter()
            .enumerate()
            .filter_map(|(k, e)| {
                let (a, b) = (*holder.get(&e.from)?, *holder.get(&e.to)?);
                (a != b).then_some((k, a, b))
            })
            .collect();

        // Rank by longest path, dropping DFS back edges.
        let n = items.len();
        let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
        for &(_, a, b) in &local {
            if !out[a].contains(&b) {
                out[a].push(b);
            }
        }
        let mut state = vec![0u8; n];
        let mut order = Vec::with_capacity(n);
        let mut fwd: Vec<Vec<usize>> = vec![Vec::new(); n];
        fn visit(i: usize, out: &[Vec<usize>], state: &mut [u8], fwd: &mut [Vec<usize>], order: &mut Vec<usize>) {
            state[i] = 1;
            for &t in &out[i] {
                if state[t] == 1 {
                    continue;
                }
                fwd[i].push(t);
                if state[t] == 0 {
                    visit(t, out, state, fwd, order);
                }
            }
            state[i] = 2;
            order.push(i);
        }
        for i in 0..n {
            if state[i] == 0 {
                visit(i, &out, &mut state, &mut fwd, &mut order);
            }
        }
        let mut rank = vec![0usize; n];
        for &i in order.iter().rev() {
            for &t in &fwd[i] {
                rank[t] = rank[t].max(rank[i] + 1);
            }
        }
        let rank_count = rank.iter().copied().max().unwrap_or(0) + 1;
        let mut ranks: Vec<Vec<usize>> = vec![Vec::new(); rank_count];
        for i in 0..n {
            ranks[rank[i]].push(i);
        }

        let main = |w: f32, h: f32| if dir == Dir::H { w } else { h };
        let cross = |w: f32, h: f32| if dir == Dir::H { h } else { w };
        let cross_of = |b: &Rect| if dir == Dir::H { b.y + b.h / 2. } else { b.x + b.w / 2. };

        // Main-axis gap after each rank: room for the labels of the edges that cross it.
        let rank_size: Vec<f32> = ranks.iter().map(|r| r.iter().map(|&i| main(items[i].w, items[i].h)).fold(0., f32::max)).collect();
        let gaps: Vec<f32> = (0..ranks.len())
            .map(|r| {
                let mut g = gap(dir);
                for &(k, a, b) in &local {
                    let Some(text) = self.label_of(&self.drawn[k].members) else { continue };
                    let (ra, rb) = (rank[a], rank[b]);
                    if ra.min(rb) != r || ra.max(rb) != r + 1 {
                        continue;
                    }
                    if dir == Dir::H {
                        let pad = |i: usize| if items[i].block.is_some() { PAD_SIDE } else { 0. };
                        g = g.max(chip_width(text) + 12. - pad(a) - pad(b));
                    } else if local.iter().any(|&(o, oa, ob)| oa == b && ob == a && self.label_of(&self.drawn[o].members).is_some()) {
                        // A labelled edge and its labelled reverse share the gap: two chips, one above the other.
                        g = g.max(72.);
                    }
                }
                g
            })
            .collect();

        // Cross positions: each rank in barycentre order, each item pulled in line with the items that point at it.
        let mut placed_cross: Vec<Option<f32>> = vec![None; n];
        for row in ranks.iter_mut() {
            let want: Vec<(usize, Option<f32>)> = row
                .iter()
                .map(|&it| {
                    let ins: Vec<f32> = local
                        .iter()
                        .filter(|&&(_, a, b)| b == it && placed_cross[a].is_some())
                        .map(|&(k, a, _)| {
                            let e = &self.drawn[k];
                            placed_cross[a].unwrap() + cross_of(&rel[&e.from]) - cross_of(&rel[&e.to])
                        })
                        .collect();
                    (it, (!ins.is_empty()).then(|| ins.iter().sum::<f32>() / ins.len() as f32))
                })
                .collect();
            let key = |it: usize| want.iter().find(|(i, _)| *i == it).and_then(|(_, w)| *w).unwrap_or(f32::INFINITY);
            row.sort_by(|&p, &q| {
                let (kp, kq) = (key(p), key(q));
                let by_key = if kp.is_infinite() && kq.is_infinite() { std::cmp::Ordering::Equal } else { kp.total_cmp(&kq) };
                by_key.then(p.cmp(&q))
            });
            let mut end = f32::NEG_INFINITY;
            for &it in row.iter() {
                let w = want.iter().find(|(i, _)| *i == it).and_then(|(_, w)| *w);
                let pos = if end == f32::NEG_INFINITY {
                    w.unwrap_or(0.)
                } else {
                    w.unwrap_or(end + CROSS_GAP).max(end + CROSS_GAP)
                };
                placed_cross[it] = Some(pos);
                end = pos + cross(items[it].w, items[it].h);
            }
        }
        let min_cross = placed_cross.iter().flatten().copied().fold(0., f32::min);

        let mut positions: Vec<(usize, f32, f32)> = Vec::with_capacity(n);
        let mut at = 0.;
        for (r, row) in ranks.iter().enumerate() {
            for &it in row {
                let m = at + (rank_size[r] - main(items[it].w, items[it].h)) / 2.;
                let c = placed_cross[it].unwrap_or(0.) - min_cross;
                positions.push(if dir == Dir::H { (it, m, c) } else { (it, c, m) });
            }
            at += rank_size[r] + if r + 1 < ranks.len() { gaps[r] } else { 0. };
        }
        let mut boxes = Vec::new();
        let mut placed = Vec::with_capacity(n);
        let (mut w, mut h) = (0f32, 0f32);
        for &(it, x, y) in &positions {
            let item = &items[it];
            boxes.push((item.vid.clone(), Rect { x, y, w: item.w, h: item.h }));
            if let Some(block) = &item.block {
                for (vid, b) in &block.boxes {
                    boxes.push((vid.clone(), Rect { x: x + PAD_SIDE + b.x, y: y + PAD_TOP + b.y, w: b.w, h: b.h }));
                }
            }
            placed.push((item.vid.clone(), x, y));
            w = w.max(x + item.w);
            h = h.max(y + item.h);
        }
        Block { w, h, boxes, items: placed }
    }
}

/// Lays out one level of the diagram (`level`: the open group's id, "" for the whole diagram). `margin`: canvas
/// padding around the content (x, top, bottom).
pub fn layout_blueprint(
    nodes: &[BlueprintNode],
    groups: &[BlueprintGroup],
    edges: &[BlueprintEdge],
    level: &str,
    narrow: bool,
    margin: (f32, f32, f32),
) -> BlueprintLayout {
    let group_index: HashMap<&str, usize> = groups.iter().enumerate().map(|(i, g)| (g.id.as_ref(), i)).collect();
    let mut ctx = Ctx { nodes, groups, edges, level, narrow, group_index, ports: Vec::new(), drawn: Vec::new() };
    let node_index: HashMap<&str, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id.as_ref(), i)).collect();

    // Drawn edges: endpoints mapped to drawn items; edges leaving the level end at a port per outside node.
    let mut ports: Vec<(String, PortDir, String)> = Vec::new();
    let mut drawn: Vec<Drawn> = Vec::new();
    for (k, e) in edges.iter().enumerate() {
        let (Some(&na), Some(&nb)) = (node_index.get(e.from.as_ref()), node_index.get(e.to.as_ref())) else { continue };
        let (a, b) = (ctx.inside(na), ctx.inside(nb));
        if a.is_none() && b.is_none() {
            continue;
        }
        let mut set_port = |vid: String, dir: PortDir, label: String| {
            match ports.iter_mut().find(|(v, _, _)| *v == vid) {
                Some(port) => *port = (vid, dir, label),
                None => ports.push((vid, dir, label)),
            }
        };
        let from = a.unwrap_or_else(|| {
            let vid = format!("p:in:{}", e.from);
            set_port(vid.clone(), PortDir::In, format!("from {}", nodes[na].label));
            vid
        });
        let to = b.unwrap_or_else(|| {
            let vid = format!("p:out:{}", e.to);
            set_port(vid.clone(), PortDir::Out, format!("to {}", nodes[nb].label));
            vid
        });
        if from == to {
            continue;
        }
        match drawn.iter_mut().find(|d| d.from == from && d.to == to) {
            Some(d) => d.members.push(k),
            None => drawn.push(Drawn { from, to, members: vec![k] }),
        }
    }
    ctx.ports = ports;
    ctx.drawn = drawn;

    let base = if narrow { Dir::V } else { Dir::H };
    let root = ctx.layout_container(level, base);
    let (mx, mt, mb) = margin;
    let abs: Vec<(String, Rect)> =
        root.boxes.iter().map(|(vid, b)| (vid.clone(), Rect { x: b.x + mx, y: b.y + mt, ..*b })).collect();
    let abs_of = |vid: &str| abs.iter().find(|(v, _)| v == vid).map(|(_, r)| *r);

    let count_in = |gid: &str| {
        nodes.iter().filter(|n| ctx.within(ctx.container_of(n), gid)).count()
            + groups.iter().filter(|g| g.id.as_ref() != gid && ctx.within(&g.id, gid)).count()
    };
    let mut laid_nodes = Vec::new();
    let mut laid_groups = Vec::new();
    let mut laid_ports = Vec::new();
    for (vid, rect) in &abs {
        if let Some(id) = vid.strip_prefix("n:") {
            laid_nodes.push(LaidNode { vid: vid.clone(), rect: *rect, node: node_index[id] });
        } else if let Some(id) = vid.strip_prefix("g:") {
            let g = ctx.group_index[id];
            laid_groups.push(LaidGroup {
                vid: vid.clone(),
                rect: *rect,
                group: g,
                depth: ctx.depth_of(id),
                count: count_in(id),
                nodes: nodes.iter().filter(|n| ctx.within(ctx.container_of(n), id)).count(),
                collapsed: ctx.collapsed(id),
            });
        } else if let Some((_, dir, label)) = ctx.ports.iter().find(|(v, _, _)| v == vid) {
            laid_ports.push(LaidPort { vid: vid.clone(), rect: *rect, dir: *dir, label: label.clone() });
        }
    }
    // Outer groups first, so inner ones draw over them.
    laid_groups.sort_by_key(|g| g.depth);

    let laid_edges: Vec<LaidEdge> = ctx
        .drawn
        .iter()
        .filter_map(|d| {
            let twin = ctx.drawn.iter().any(|o| o.from == d.to && o.to == d.from);
            let shift = if twin { if d.from < d.to { -TWIN_GAP } else { TWIN_GAP } } else { 0. };
            let pts = route(abs_of(&d.from)?, abs_of(&d.to)?, base, shift);
            // On the longest segment: its middle, or 30% along for twins (which run opposite ways), so their two
            // chips sit at opposite ends.
            let label = ctx.label_of(&d.members).map(|text| {
                let f = if twin { 0.3 } else { 0.5 };
                let (mut best, mut at) = (0., pts[0]);
                for w in pts.windows(2) {
                    let (a, b) = (w[0], w[1]);
                    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                    if len > best {
                        best = len;
                        at = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
                    }
                }
                (at.0, at.1, text.to_owned())
            });
            Some(LaidEdge {
                key: format!("{}>{}", d.from, d.to),
                from: d.from.clone(),
                to: d.to.clone(),
                points: pts,
                label,
                kind: edges[d.members[0]].kind,
                members: d.members.clone(),
            })
        })
        .collect();

    let outline = root.items.iter().filter_map(|(vid, _, _)| abs_of(vid)).collect();
    let inside = (0..nodes.len()).filter_map(|i| Some((nodes[i].id.to_string(), ctx.inside(i)?))).collect();
    let port_vids = ctx.ports.iter().map(|(v, _, _)| v.clone()).collect();
    BlueprintLayout {
        nodes: laid_nodes,
        groups: laid_groups,
        ports: laid_ports,
        edges: laid_edges,
        outline,
        width: root.w + mx * 2.,
        height: root.h + mt + mb,
        inside,
        port_vids,
    }
}

/// Points of an orthogonal route from box `s` to box `t`: straight where they overlap across the line, an elbow when
/// `t` lies ahead along the base direction, an L that comes back into `t`'s near side otherwise. `shift` moves a
/// straight edge sideways, so an edge and its reverse twin run side by side instead of on top of each other.
pub fn route(s: Rect, t: Rect, dir: Dir, shift: f32) -> Vec<(f32, f32)> {
    let (scx, scy) = s.centre();
    let (tcx, tcy) = t.centre();
    let ox = (s.x + s.w).min(t.x + t.w) - s.x.max(t.x);
    let oy = (s.y + s.h).min(t.y + t.h) - s.y.max(t.y);
    // JS `Math.round`: halves round up.
    let round = |v: f32| (v + 0.5).floor();
    if ox >= 24. {
        let x = round(s.x.max(t.x) + ox / 2.) + shift;
        return if t.y >= s.y + s.h { vec![(x, s.y + s.h), (x, t.y)] } else { vec![(x, s.y), (x, t.y + t.h)] };
    }
    if oy >= 16. {
        let y = round(s.y.max(t.y) + oy / 2.) + shift;
        return if t.x >= s.x + s.w { vec![(s.x + s.w, y), (t.x, y)] } else { vec![(s.x, y), (t.x + t.w, y)] };
    }
    if dir == Dir::H {
        if t.x >= s.x + s.w {
            let mx = round((s.x + s.w + t.x) / 2.);
            return vec![(s.x + s.w, scy), (mx, scy), (mx, tcy), (t.x, tcy)];
        }
        let sx = if tcx < scx { s.x } else { s.x + s.w };
        return vec![(sx, scy), (tcx, scy), (tcx, if scy > tcy { t.y + t.h } else { t.y })];
    }
    if t.y >= s.y + s.h {
        let my = round((s.y + s.h + t.y) / 2.);
        return vec![(scx, s.y + s.h), (scx, my), (tcx, my), (tcx, t.y)];
    }
    let sy = if tcy < scy { s.y } else { s.y + s.h };
    vec![(scx, sy), (scx, tcy), (if scx > tcx { t.x + t.w } else { t.x }, tcy)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blueprint::demo;

    #[test]
    fn widths_follow_the_web_formulas() {
        // "Processor" (9 chars) / "messages" (8): max(65.7, 52.8) + 57 = 122.7 → 124 minimum.
        assert_eq!(card_width("Processor", "messages", true), 124.);
        assert_eq!(card_width("A very long node label indeed", "", true), 200.);
        assert_eq!(chip_width("createSurface"), 90.);
    }

    #[test]
    fn demo_overview_nests_groups_and_ranks_left_to_right() {
        let (nodes, groups, edges) = demo();
        let l = layout_blueprint(&nodes, &groups, &edges, "", false, (16., 16., 44.));
        assert_eq!(l.nodes.len(), 8);
        assert_eq!(l.groups.len(), 3);
        assert!(l.ports.is_empty());
        // Groups sort outer first; the renderer is nested in the client app.
        assert_eq!(l.groups.iter().map(|g| g.depth).collect::<Vec<_>>(), vec![1, 1, 2]);
        let rect = |vid: &str| l.rect_of(vid).unwrap();
        // The stream sits between the agent host and the client app, left to right.
        assert!(rect("g:host").x + rect("g:host").w < rect("n:stream").x);
        assert!(rect("n:stream").x + rect("n:stream").w < rect("g:client").x);
        // Inside the host (flipped, top to bottom): the model above the SDK, one column.
        assert!(rect("n:model").y + NODE_H < rect("n:sdk").y);
        assert_eq!(rect("n:model").x, rect("n:sdk").x);
        assert_eq!(l.visual_of("processor", true).as_deref(), Some("n:processor"));
    }

    #[test]
    fn narrow_overview_closes_top_groups_and_opened_levels_get_ports() {
        let (nodes, groups, edges) = demo();
        let l = layout_blueprint(&nodes, &groups, &edges, "", true, (14., 14., 44.));
        assert!(l.groups.iter().all(|g| g.collapsed));
        assert_eq!(l.visual_of("processor", true).as_deref(), Some("g:client"));
        let opened = layout_blueprint(&nodes, &groups, &edges, "client", false, (16., 16., 44.));
        // The stream feeds the processor and the data model writes back: one in-port, one out-port.
        let labels: Vec<_> = opened.ports.iter().map(|p| (p.dir, p.label.as_str())).collect();
        assert_eq!(labels, vec![(PortDir::In, "from SSE stream"), (PortDir::Out, "to SSE stream")]);
    }

    #[test]
    fn routes_run_straight_when_boxes_overlap() {
        let a = Rect { x: 0., y: 0., w: 100., h: 52. };
        let b = Rect { x: 140., y: 0., w: 100., h: 52. };
        assert_eq!(route(a, b, Dir::H, 0.), vec![(100., 26.), (140., 26.)]);
        let c = Rect { x: 140., y: 100., w: 100., h: 52. };
        assert_eq!(route(a, c, Dir::H, 0.), vec![(100., 26.), (120., 26.), (120., 126.), (140., 126.)]);
    }
}
