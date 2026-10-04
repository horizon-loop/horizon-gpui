//! `Sparkline`: minimal trend line, one path, an optional area fill and a dot on the last point (web
//! `data/Sparkline.tsx`).
//!
//! Web geometry: points at `PAD + i * step`, `PAD + (1 - (v - min) / span) * (h - 2 PAD)` with `PAD = 3`; line stroke
//! 1.5 round caps and joins in the tone hue (`TONE_TEXT`); area = the line closed down to the bottom edge, filled with
//! the hue fading from 28% to 0 (top to bottom of the area's bounding box); dot r 2.5 on the last point. `ai`: the line
//! is the AI gradient (ai-1, ai-2 at 55%, ai-3 across the width), the area ai-2, the dot ai-3. Fluid (`fill_width`)
//! sparklines stretch the drawing to the parent's width with an unscaled 1.5px stroke and a round 5px dot.
//!
//! Native: one `canvas`. The geometry is computed from the canvas bounds at prepaint, so fluid and fixed widths are the
//! same code: paths for the area, the line and the dot, painted with `paint_path` (GPU-tessellated, 4x MSAA). The AI
//! line paints twice (GPUI gradients have two stops; see [`crate::paint::ai_fill`]).
//!
//! Draw-in (`animate`, fixed width, default on): the line is revealed left to right over 600ms `--hz-ease-out` (CSS
//! animates the stroke dash, so the reveal follows path length rather than x; same start and end). It runs in an
//! isolated cached view keyed by the sparkline's id, requests frames only for those 600ms and none under reduced
//! motion.

use crate::paint::ease_out;
use gpui::{
    Animation, AnimationExt, App, Background, Bounds, Context, ElementId, Hsla, IntoElement, ParentElement, Path,
    PathBuilder, PathStyle, Pixels, Render, RenderOnce, StrokeOptions, StyleRefinement, Styled, Window, canvas, div,
    linear_color_stop, linear_gradient, point, px, relative,
};
use horizon_core::{ActiveTheme, Theme, Tone, motion};
use lyon_tessellation::{LineCap, LineJoin};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

const PAD: f32 = 3.;
const STROKE: f32 = 1.5;
const DOT_R: f32 = 2.5;
const DRAW: Duration = Duration::from_millis(600);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Width {
    Px(f32),
    Fill,
}

#[derive(IntoElement)]
pub struct Sparkline {
    data: Arc<[f32]>,
    width: Width,
    height: f32,
    tone: Tone,
    area: bool,
    animate: bool,
    id: Option<ElementId>,
}

impl Sparkline {
    /// 120 x 32, accent, area on, draw-in on (the web defaults).
    pub fn new(data: impl Into<Arc<[f32]>>) -> Self {
        Sparkline {
            data: data.into(),
            width: Width::Px(120.),
            height: 32.,
            tone: Tone::Accent,
            area: true,
            animate: true,
            id: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Width::Px(width);
        self
    }

    /// Web `width="100%"`: fills the parent's width (no draw-in).
    pub fn fill_width(mut self) -> Self {
        self.width = Width::Fill;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Fill under the line fading to transparent. Default true.
    pub fn area(mut self, area: bool) -> Self {
        self.area = area;
        self
    }

    /// Draw the line in over 600ms on first render (fixed width only). Default true.
    pub fn animate(mut self, animate: bool) -> Self {
        self.animate = animate;
        self
    }

    /// Keys the draw-in view. Default: a hash of the data, size and tone, unique unless two identical sparklines
    /// share a parent.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The drawing's points in local px for `width` x `height` (web geometry: `PAD` 3, max at the top pad).
    pub fn points(data: &[f32], width: f32, height: f32) -> Vec<(f32, f32)> {
        points(data, width, height)
    }

    /// Whether the draw-in runs.
    pub fn animates(&self, cx: &App) -> bool {
        self.animate && matches!(self.width, Width::Px(_)) && self.data.len() > 1 && !motion::reduced(cx)
    }

    fn default_id(&self) -> ElementId {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for v in self.data.iter() {
            v.to_bits().hash(&mut hasher);
        }
        if let Width::Px(w) = self.width {
            w.to_bits().hash(&mut hasher);
        }
        self.height.to_bits().hash(&mut hasher);
        self.tone.hash(&mut hasher);
        ElementId::Integer(hasher.finish())
    }
}

/// The resolved colours of one sparkline.
#[derive(Clone, Copy, PartialEq)]
struct Inks {
    /// Line: solid, or the AI pair (lower ai-2 → ai-3 from 55%, upper ai-1 fading out by 55%).
    line: Hsla,
    ai: Option<(Hsla, Hsla, Hsla)>,
    area: Hsla,
    dot: Hsla,
}

impl Inks {
    fn new(tone: Tone, theme: &Theme) -> Self {
        let c = &theme.color;
        match tone {
            Tone::Ai => Inks { line: c.ai_2, ai: Some((c.ai_1, c.ai_2, c.ai_3)), area: c.ai_2, dot: c.ai_3 },
            _ => {
                let hue = tone.colors(theme).hue;
                Inks { line: hue, ai: None, area: hue, dot: hue }
            }
        }
    }
}

/// Points in canvas-local px for `data` drawn in `width` x `height` (web geometry).
fn points(data: &[f32], width: f32, height: f32) -> Vec<(f32, f32)> {
    let min = data.iter().copied().fold(f32::INFINITY, f32::min);
    let max = data.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = if max - min == 0. { 1. } else { max - min };
    let step = if data.len() > 1 { (width - PAD * 2.) / (data.len() - 1) as f32 } else { 0. };
    data.iter()
        .enumerate()
        .map(|(i, v)| (PAD + i as f32 * step, PAD + (1. - (v - min) / span) * (height - PAD * 2.)))
        .collect()
}

struct Paths {
    area: Option<Path<Pixels>>,
    line: Option<Path<Pixels>>,
    dot: Option<Path<Pixels>>,
    /// The line's right end in window px (the draw-in clip).
    origin_x: Pixels,
    width: Pixels,
}

fn build(data: &[f32], area: bool, bounds: Bounds<Pixels>) -> Paths {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let at = |(x, y): (f32, f32)| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
    let pts = points(data, w, h);
    let mut paths = Paths { area: None, line: None, dot: None, origin_x: bounds.origin.x, width: bounds.size.width };
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else { return paths };
    if pts.len() > 1 {
        if area {
            let mut fill = PathBuilder::fill();
            fill.move_to(at(first));
            for &p in &pts[1..] {
                fill.line_to(at(p));
            }
            fill.line_to(at((last.0, h)));
            fill.line_to(at((first.0, h)));
            fill.close();
            paths.area = fill.build().ok();
        }
        let options = StrokeOptions::default()
            .with_line_width(STROKE)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round);
        let mut line = PathBuilder::stroke(px(STROKE)).with_style(PathStyle::Stroke(options));
        line.move_to(at(first));
        for &p in &pts[1..] {
            line.line_to(at(p));
        }
        paths.line = line.build().ok();
    }
    let mut dot = PathBuilder::fill();
    let center = at(last);
    let r = px(DOT_R);
    dot.move_to(point(center.x + r, center.y));
    dot.arc_to(point(r, r), px(0.), false, false, point(center.x - r, center.y));
    dot.arc_to(point(r, r), px(0.), false, false, point(center.x + r, center.y));
    dot.close();
    paths.dot = dot.build().ok();
    paths
}

/// The canvas painting one sparkline; `reveal` (0..1) clips the line from the left.
fn drawing(data: Arc<[f32]>, area: bool, inks: Inks, reveal: f32) -> impl IntoElement {
    canvas(
        move |bounds, _, _| build(&data, area, bounds),
        move |_, paths, window, _| {
            if let Some(path) = paths.area {
                let fill = linear_gradient(
                    180.,
                    linear_color_stop(inks.area.opacity(0.28), 0.),
                    linear_color_stop(inks.area.opacity(0.), 1.),
                );
                window.paint_path(path, fill);
            }
            if let Some(path) = paths.line {
                let paint = |window: &mut Window| match inks.ai {
                    Some((ai_1, ai_2, ai_3)) => {
                        let lower = linear_gradient(90., linear_color_stop(ai_2, 0.55), linear_color_stop(ai_3, 1.));
                        let upper =
                            linear_gradient(90., linear_color_stop(ai_1, 0.), linear_color_stop(ai_1.opacity(0.), 0.55));
                        window.paint_path(path.clone(), lower);
                        window.paint_path(path.clone(), upper);
                    }
                    None => window.paint_path(path.clone(), Background::from(inks.line)),
                };
                if reveal >= 1. {
                    paint(window);
                } else {
                    let mut mask = window.content_mask();
                    let right = paths.origin_x + paths.width * reveal;
                    mask.bounds.size.width = (right - mask.bounds.origin.x).max(px(0.)).min(mask.bounds.size.width);
                    window.with_content_mask(Some(mask), |window| paint(window));
                }
            }
            if let Some(path) = paths.dot {
                window.paint_path(path, inks.dot);
            }
        },
    )
    .size_full()
}

struct DrawInView {
    data: Arc<[f32]>,
    area: bool,
    inks: Inks,
}

impl Render for DrawInView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (data, area, inks) = (self.data.clone(), self.area, self.inks);
        div().size_full().with_animation("draw", Animation::new(DRAW).with_easing(ease_out), move |this, t| {
            this.child(drawing(data.clone(), area, inks, t))
        })
    }
}

impl RenderOnce for Sparkline {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let inks = Inks::new(self.tone, cx.theme());
        let animates = self.animates(cx);
        let base = match self.width {
            Width::Px(w) => div().flex_none().w(px(w)),
            Width::Fill => div().w(relative(1.)).min_w_0(),
        }
        .relative()
        .h(px(self.height));
        if animates {
            let id = self.id.clone().unwrap_or_else(|| self.default_id());
            let (data, area) = (self.data.clone(), self.area);
            let style = StyleRefinement::default().absolute().inset_0();
            let view = motion::isolated(
                id,
                style,
                window,
                cx,
                |_| DrawInView { data: data.clone(), area, inks },
                |view: &mut DrawInView| {
                    let changed = view.data != data || view.area != area || view.inks != inks;
                    view.data = data.clone();
                    view.area = area;
                    view.inks = inks;
                    changed
                },
            );
            base.child(view)
        } else {
            base.child(drawing(self.data, self.area, inks, 1.))
        }
    }
}
