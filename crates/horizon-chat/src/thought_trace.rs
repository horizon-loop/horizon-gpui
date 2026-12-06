//! `ThoughtTrace` (web `ai/ThoughtTrace.tsx`; GPUIX `ai/ThoughtTrace.tsx`): the agent's visible working, a collapsible
//! trace with a live header and one of four bodies (steps, reasoning, search, coding).
//!
//! Web look: `flex flex-col gap-2 text-hz-base`. Header button `h-7 w-fit gap-1.5 rounded-hz-control pr-1.5`: the
//! Sparkle (16, `ai-2`, turning every 3 s while busy), the label (`font-medium`, `fg-muted` settled, `hz-ai-shimmer`
//! busy) and a 16px `fg-subtle` chevron (up while open). Body `flex-col gap-2`, `pl-1.5` except for steps:
//! - steps: `ml-1.5 gap-2.5 border-l border-hz-line-strong pl-4`; a row is a 16px icon slot (AI spinner 14 active,
//!   `success` check done, 6px `fg-subtle` dot pending) and the label (`hz-ai-shimmer` / `fg` / `fg-muted`) over an
//!   optional `text-hz-sm fg-muted` detail.
//! - reasoning: `text-hz-md italic fg-muted`, clamped to 4 lines while collapsed (the body stays shown).
//! - search: "N sources" (`text-hz-sm fg-muted`) over wrapped source pills (`h-6 max-w-56 rounded-full bg-hz-hover-2
//!   px-2.5 text-hz-sm`, a 14px `fg-subtle` globe, links when the url is safe).
//! - coding: `rounded-hz-card bg-hz-inset px-3 py-2 font-hz-mono text-hz-sm leading-5`, Kotlin-highlighted.
//!
//! Simulation (`simulate`): steps advance every 900 ms, sources every 700 ms, reasoning / code stream 2 characters
//! per 16 ms, then the trace settles and `on_settled` fires once per content. The timer lives in a small keyed state
//! entity that notifies only while it runs; under reduced motion (or `animated(false)`) it settles at once.
//! Everything that loops (sparkle turn, spinner, shimmer) is an isolated cached view that rests with no frames under
//! reduced motion.

use horizon_core::sp;
use crate::chips::SourceChip;
use crate::look::{AiLabel, ai_spinner};
use crate::types::{Source, StepState, ThoughtStatus, ThoughtStep, ThoughtTraceData, ThoughtVariant};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Div, ElementId, FontWeight, Hsla, IntoElement,
    ParentElement, Refineable, Render, RenderOnce, Role, SharedString, StyleRefinement, Styled, StyledText, Task,
    TextRun, Transformation, Window, div, ease_out_quint, percentage, prelude::*, px,
};
use horizon_core::components::text::web_text;
use horizon_core::components::{Icon, IconName, Text, TextSize, icon_svg};
use horizon_core::{ActiveTheme, interaction, motion};
use horizon_text::{Language, highlight, styled_code, styled_code_from_lines};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::Duration;

const STEP_MS: u64 = 900;
const SOURCE_MS: u64 = 700;
const TICK_MS: u64 = 16;
const CHARS_PER_TICK: usize = 2;
/// Simulated elapsed time per streamed character (2 per 16 ms tick).
const CHAR_MS: u64 = 8;
/// Web `hz-animate-spin [animation-duration:3s]` on the busy Sparkle.
const SPARKLE_TURN: Duration = Duration::from_secs(3);
/// Room for a source title in its 224px pill (`max-w-56` minus `px-2.5` and the 14px globe with its 6px gap).
const CHIP_TITLE_MAX: f32 = 224. - 20. - 14. - 6.;
/// The typing caret inside streamed text: a thin space painted with the AI colour (a ~2px bar that wraps with the
/// last word), as GPUIX's `CARET_CHAR`.
const CARET: &str = "\u{2009}";

type CollapsedHandler = Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>;
type SettledHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Web `formatElapsed`: whole seconds (at least 1), minutes past 60 s ("1m 5s").
fn format_elapsed(ms: u64) -> String {
    let s = ((ms as f64 / 1000.).round() as u64).max(1);
    if s < 60 { format!("{s}s") } else { format!("{}m {}s", s / 60, s % 60) }
}

/// A collapsible trace of the agent's working. `collapsed` is controlled; otherwise the open state lives in keyed
/// element state under `id`, starting at `default_collapsed`.
#[derive(IntoElement)]
pub struct ThoughtTrace {
    id: ElementId,
    data: ThoughtTraceData,
    collapsed: Option<bool>,
    default_collapsed: bool,
    on_collapsed_change: Option<CollapsedHandler>,
    simulate: bool,
    animated: bool,
    on_settled: Option<SettledHandler>,
    style: StyleRefinement,
}

impl ThoughtTrace {
    pub fn new(id: impl Into<ElementId>, data: ThoughtTraceData) -> Self {
        ThoughtTrace {
            id: id.into(),
            data,
            collapsed: None,
            default_collapsed: false,
            on_collapsed_change: None,
            simulate: false,
            animated: true,
            on_settled: None,
            style: StyleRefinement::default(),
        }
    }

    /// Controlled collapse: the owner stores it and updates it from `on_collapsed_change`.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = Some(collapsed);
        self
    }

    /// Uncontrolled starting state. Default open.
    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.default_collapsed = collapsed;
        self
    }

    /// Called with the next collapse state when the header is pressed (click, Enter, Space).
    pub fn on_collapsed_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_collapsed_change = Some(Rc::new(handler));
        self
    }

    /// Plays the trace itself: steps every 900 ms, sources every 700 ms, text 2 characters per 16 ms, then settles.
    /// Instant under reduced motion. Default off.
    pub fn simulate(mut self, simulate: bool) -> Self {
        self.simulate = simulate;
        self
    }

    /// `false` holds every live look (sparkle turn, spinner, shimmer, simulation) at its resting frame, as reduced
    /// motion does: no frames. Default on.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Fires once per settled content while simulating (new steps, sources or text start a new run).
    pub fn on_settled(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_settled = Some(Rc::new(handler));
        self
    }
}

impl Styled for ThoughtTrace {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Simulation progress for one content: a cursor that climbs to `total` (steps or sources revealed, characters
/// streamed), one tick at a time. Lives in keyed element state; notifies (and so re-renders its owner) only while
/// the timer runs.
#[derive(Default)]
struct Sim {
    /// The content the timer runs (or ran) for.
    run: Option<u64>,
    cursor: usize,
    /// The content `on_settled` last fired for.
    settled_for: Option<u64>,
    _timer: Option<Task<()>>,
}

impl Sim {
    fn start(&mut self, key: u64, total: usize, per_tick: usize, every: Duration, cx: &mut Context<Self>) {
        self.run = Some(key);
        self.cursor = 0;
        self._timer = (total > 0).then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(every).await;
                    let Ok(done) = this.update(cx, |sim, cx| {
                        sim.cursor = (sim.cursor + per_tick).min(total);
                        cx.notify();
                        sim.cursor >= total
                    }) else {
                        return;
                    };
                    if done {
                        return;
                    }
                }
            })
        });
    }

    fn stop(&mut self) {
        self.run = None;
        self._timer = None;
    }
}

/// What one frame shows: derived from the data, or from the simulation cursor.
struct Frame {
    settled: bool,
    elapsed: Option<u64>,
    /// Steps or sources shown (all unless simulating).
    shown_items: usize,
    /// While simulating steps: the cursor (steps before it are done, it is active).
    step_cursor: Option<usize>,
    /// Characters of the reasoning / code shown.
    shown_chars: usize,
}

fn content_key(data: &ThoughtTraceData, text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.variant.hash(&mut hasher);
    for step in &data.steps {
        step.id.hash(&mut hasher);
    }
    data.sources.len().hash(&mut hasher);
    text.hash(&mut hasher);
    hasher.finish()
}

/// The first `chars` characters of `text`.
fn prefix(text: &str, chars: usize) -> &str {
    text.char_indices().nth(chars).map_or(text, |(at, _)| &text[..at])
}

impl RenderOnce for ThoughtTrace {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ThoughtTrace {
            id, data, collapsed, default_collapsed, on_collapsed_change, simulate, animated, on_settled, style,
        } = self;
        let live = animated && !motion::reduced(cx);
        let variant = data.variant;
        let textual = matches!(variant, ThoughtVariant::Reasoning | ThoughtVariant::Coding);
        let text: SharedString = match variant {
            ThoughtVariant::Coding => data.code.clone().unwrap_or_default(),
            _ => data.reasoning.clone().unwrap_or_default(),
        };
        let total = if textual {
            text.chars().count()
        } else if variant == ThoughtVariant::Search {
            data.sources.len()
        } else {
            data.steps.len()
        };

        // Collapse: controlled, or keyed state under the trace's id.
        let collapsed_state = collapsed
            .is_none()
            .then(|| window.use_keyed_state((id.clone(), "collapsed"), cx, |_, _| default_collapsed));
        let is_collapsed = collapsed.unwrap_or_else(|| collapsed_state.as_ref().is_some_and(|s| *s.read(cx)));

        // Progress: the simulation's cursor, or the data as given.
        let frame = if simulate {
            let key = content_key(&data, &text);
            let sim = window.use_keyed_state((id.clone(), "sim"), cx, |_, _| Sim::default());
            let cursor = sim.update(cx, |sim, cx| {
                if !live {
                    sim.stop();
                    return total;
                }
                if sim.run != Some(key) {
                    let (per_tick, every) = match variant {
                        ThoughtVariant::Reasoning | ThoughtVariant::Coding => (CHARS_PER_TICK, TICK_MS),
                        ThoughtVariant::Search => (1, SOURCE_MS),
                        ThoughtVariant::Steps => (1, STEP_MS),
                    };
                    sim.start(key, total, per_tick, Duration::from_millis(every), cx);
                }
                sim.cursor
            });
            let settled = cursor >= total;
            let sim_elapsed = if textual {
                text.len() as u64 * CHAR_MS
            } else {
                total as u64 * if variant == ThoughtVariant::Search { SOURCE_MS } else { STEP_MS }
            };
            // `on_settled` once per settled content (deferred until after this frame, like the web's effect).
            let fire = sim.update(cx, |sim, _| {
                if !settled {
                    sim.settled_for = None;
                    false
                } else if sim.settled_for != Some(key) {
                    sim.settled_for = Some(key);
                    true
                } else {
                    false
                }
            });
            if let Some(handler) = on_settled.filter(|_| fire) {
                window.defer(cx, move |window, cx| handler(window, cx));
            }
            Frame {
                settled,
                elapsed: Some(data.elapsed_ms.unwrap_or(sim_elapsed)),
                shown_items: if variant == ThoughtVariant::Steps && live { (cursor + 1).min(total) } else { cursor },
                step_cursor: live.then_some(cursor),
                shown_chars: cursor,
            }
        } else {
            let settled = match variant {
                ThoughtVariant::Steps => data.steps.iter().all(|s| s.status == ThoughtStatus::Done),
                _ => data.elapsed_ms.is_some(),
            };
            Frame { settled, elapsed: data.elapsed_ms, shown_items: total, step_cursor: None, shown_chars: total }
        };
        // A simulated trace that settled shows every step done.
        let all_done = simulate && frame.step_cursor.is_none();

        let toggle_id: ElementId = (id.clone(), "toggle").into();
        let focus = interaction::focus(&toggle_id, window, cx);
        let label: SharedString = if frame.settled {
            match frame.elapsed {
                Some(ms) => format!("Thought for {}", format_elapsed(ms)).into(),
                None => "Thought".into(),
            }
        } else {
            "Thinking…".into()
        };
        let sparkle = sparkle((id.clone(), "sparkle").into(), !frame.settled && live, window, cx);
        let theme = cx.theme();
        let c = &theme.color;
        let base = theme.text.base;
        let header_label = if frame.settled {
            Text::new(label).weight(FontWeight::MEDIUM).color(c.fg_muted).into_any_element()
        } else {
            AiLabel::new((id.clone(), "label"), label, base.size, base.line_height)
                .weight(FontWeight::MEDIUM)
                .animated(live)
                .into_any_element()
        };
        let (radius, ring) = (theme.radius.control, c.focus_ring);
        let header = div()
            .id(toggle_id)
            .role(Role::Button)
            .aria_expanded(!is_collapsed)
            .track_focus(&focus.handle)
            .relative()
            .flex()
            .flex_none()
            .self_start()
            .items_center()
            .gap(sp(6.))
            .h(sp(28.))
            .pr(sp(6.))
            .rounded(px(radius))
            .on_click(move |_, window, cx| {
                let next = !is_collapsed;
                if let Some(state) = &collapsed_state {
                    state.update(cx, |value, cx| {
                        *value = next;
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_collapsed_change {
                    handler(&next, window, cx);
                }
            })
            .child(sparkle)
            .child(header_label)
            .child(
                Icon::new(if is_collapsed { IconName::ChevronDown } else { IconName::ChevronUp })
                    .size(sp(16.))
                    .color(c.fg_subtle),
            )
            .when(focus.visible, |this| this.child(interaction::focus_ring(radius, ring)));

        let body_shown = !is_collapsed || variant == ThoughtVariant::Reasoning;
        let body = body_shown.then(|| {
            let typing = !frame.settled && textual;
            let shown_text = prefix(&text, frame.shown_chars);
            let body = div().flex().flex_col().gap(sp(8.)).when(variant != ThoughtVariant::Steps, |this| this.pl(sp(6.)));
            match variant {
                ThoughtVariant::Steps => {
                    let rows: Vec<AnyElement> = data.steps.iter().take(frame.shown_items).enumerate().map(|(ix, step)| {
                        let status = match frame.step_cursor {
                            Some(cursor) if ix < cursor => ThoughtStatus::Done,
                            Some(cursor) if ix == cursor => ThoughtStatus::Active,
                            Some(_) => ThoughtStatus::Pending,
                            None if all_done => ThoughtStatus::Done,
                            None => step.status,
                        };
                        let row = step_row(&id, step, status, live, cx);
                        entrance(row, (id.clone(), format!("in-{}", step.id)), frame.step_cursor.is_some(), cx)
                    }).collect();
                    let c = &cx.theme().color;
                    body.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(sp(10.))
                            .ml(sp(6.))
                            .pl(sp(16.))
                            .border_l_1()
                            .border_color(c.line_strong)
                            .children(rows),
                    )
                }
                ThoughtVariant::Reasoning => {
                    let theme = cx.theme();
                    let md = theme.text.md;
                    let mut content = String::with_capacity(shown_text.len() + CARET.len());
                    content.push_str(shown_text);
                    let caret = typing.then(|| {
                        content.push_str(CARET);
                        shown_text.len()..content.len()
                    });
                    let ai = theme.color.ai_2;
                    let styled = StyledText::new(content).with_highlights(
                        caret.map(|range| (range, gpui::HighlightStyle { background_color: Some(ai), ..Default::default() })),
                    );
                    body.child(
                        div()
                            .text_size(px(md.size))
                            .line_height(px(md.line_height))
                            .italic()
                            .text_color(theme.color.fg_muted)
                            .when(is_collapsed, |this| this.line_clamp(4).text_ellipsis())
                            .child(web_text(styled)),
                    )
                }
                ThoughtVariant::Search => {
                    let shown = &data.sources[..frame.shown_items.min(data.sources.len())];
                    let count = format!("{} {}", shown.len(), if shown.len() == 1 { "source" } else { "sources" });
                    let pop = frame.step_cursor.is_some();
                    let chips: Vec<AnyElement> = shown
                        .iter()
                        .map(|source| {
                            let chip = source_chip(&id, source, window, cx);
                            entrance(chip, (id.clone(), format!("in-{}|{}", source.title, source.url.as_deref().unwrap_or(""))), pop, cx)
                        })
                        .collect();
                    body.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(sp(8.))
                            .child(Text::new(count).size(TextSize::Sm).color(cx.theme().color.fg_muted))
                            .child(div().flex().flex_wrap().gap(sp(6.)).children(chips)),
                    )
                }
                ThoughtVariant::Coding => body.child(code_box(&id, shown_text, typing, frame.settled, cx)),
            }
        });

        let mut root = div().flex().flex_col().gap(sp(8.)).text_size(px(base.size)).line_height(px(base.line_height));
        root.style().refine(&style);
        root.child(header).children(body)
    }
}

/// The header Sparkle: still, or turning once per 3 s in an isolated view.
fn sparkle(id: ElementId, turning: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let color = cx.theme().color.ai_2;
    if !turning {
        return Icon::new(IconName::Sparkle).size(sp(16.)).color(color).into_any_element();
    }
    let style = StyleRefinement::default().size(sp(16.)).flex_none();
    motion::isolated(id, style, window, cx, |_| SparkleTurn { color }, |view: &mut SparkleTurn| {
        let changed = view.color != color;
        view.color = color;
        changed
    })
}

struct SparkleTurn {
    color: Hsla,
}

impl Render for SparkleTurn {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let glyph = icon_svg(IconName::Sparkle, px(16.)).text_color(self.color);
        if motion::reduced(cx) {
            return glyph.into_any_element();
        }
        glyph
            .with_animation("sparkle-turn", Animation::new(SPARKLE_TURN).repeat(), |glyph, t| {
                glyph.with_transformation(Transformation::rotate(percentage(t)))
            })
            .into_any_element()
    }
}

/// Web `hz-animate-slide-up` (steps) / `hz-animate-pop-in` (sources), only while a simulation reveals them: fade in
/// and rise 6px over `dur-3`. Elsewhere rows appear still (a row re-entering a list viewport must not replay it).
fn entrance(element: Div, id: impl Into<ElementId>, play: bool, cx: &App) -> AnyElement {
    if !play {
        return element.into_any_element();
    }
    let duration = Duration::from_secs_f32(cx.theme().duration.d3);
    element
        .relative()
        .with_animation(id, Animation::new(duration).with_easing(ease_out_quint()), |el, t| {
            el.opacity(t).top(px(6. * (1. - t)))
        })
        .into_any_element()
}

fn step_row(trace: &ElementId, step: &ThoughtStep, status: ThoughtStatus, live: bool, cx: &mut App) -> Div {
    let theme = cx.theme();
    let c = &theme.color;
    let base = theme.text.base;
    let icon = match status {
        ThoughtStatus::Active => ai_spinner((trace.clone(), format!("spin-{}", step.id)), 14., live, theme),
        ThoughtStatus::Done => Icon::new(IconName::Check).size(sp(16.)).color(c.success).into_any_element(),
        ThoughtStatus::Pending => div().size(sp(6.)).rounded_full().bg(c.fg_subtle).into_any_element(),
    };
    let (fg, muted, sm) = (c.fg, c.fg_muted, theme.text.sm);
    let label = match status {
        ThoughtStatus::Active => {
            AiLabel::new((trace.clone(), format!("label-{}", step.id)), step.label.clone(), base.size, base.line_height)
                .animated(live)
                .into_any_element()
        }
        ThoughtStatus::Done => div().text_color(fg).child(web_text(step.label.clone())).into_any_element(),
        ThoughtStatus::Pending => div().text_color(muted).child(web_text(step.label.clone())).into_any_element(),
    };
    let state = match status {
        ThoughtStatus::Done => StepState::Done,
        ThoughtStatus::Active => StepState::Active,
        ThoughtStatus::Pending => StepState::Pending,
    };
    div()
        .flex()
        .items_start()
        .gap(sp(8.))
        .child(
            div()
                .id((trace.clone(), format!("step-{}", step.id)))
                .role(Role::ListItem)
                .aria_label(format!("{}: {}", state.label(), step.label))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(sp(16.))
                .child(icon),
        )
        .child(
            div().flex().flex_col().min_w_0().child(label).children(step.detail.clone().map(|detail| {
                div().text_size(px(sm.size)).line_height(px(sm.line_height)).text_color(muted).child(web_text(detail))
            })),
        )
}

/// A source pill (web `inline-flex h-6 max-w-56 items-center gap-1.5 rounded-full bg-hz-hover-2 px-2.5 text-hz-sm
/// text-hz-fg`): a 14px `fg-subtle` globe and the truncated title; a link when the url is safe.
fn source_chip(trace: &ElementId, source: &Source, window: &mut Window, cx: &mut App) -> Div {
    let theme = cx.theme();
    let c = &theme.color;
    let sm = theme.text.sm;
    let (fg, subtle, fill) = (c.fg, c.fg_subtle, c.hover_2);
    // Exact (fractional) width like CSS when the title fits, so a row of pills does not drift; ellipsis otherwise.
    let run = window.text_style().to_run(source.title.len());
    let width = window.text_system().shape_line(source.title.clone(), px(sm.size), &[run], None).width;
    let title = if f32::from(width) <= CHIP_TITLE_MAX {
        div().flex_none().w(width).whitespace_nowrap().child(web_text(source.title.clone()))
    } else {
        div().flex_shrink(1.).min_w_0().truncate().child(web_text(source.title.clone()))
    };
    let body = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(sp(6.))
        .h(sp(24.))
        .max_w(sp(224.))
        .min_w_0()
        .px(sp(10.))
        .rounded_full()
        .bg(fill)
        .text_size(px(sm.size))
        .line_height(px(sm.line_height))
        .text_color(fg)
        .whitespace_nowrap()
        .child(Icon::new(IconName::Globe).size(sp(14.)).color(subtle))
        .child(title);
    let key = format!("source-{}|{}", source.title, source.url.as_deref().unwrap_or(""));
    div().flex().child(SourceChip::new((trace.clone(), key), source.url.clone(), body))
}

/// The coding variant's code box: Kotlin from the content cache once settled; highlighted directly (never cached)
/// while it streams, with the caret after the last character.
fn code_box(trace: &ElementId, code: &str, typing: bool, settled: bool, cx: &mut App) -> impl IntoElement {
    let theme = cx.theme();
    let (mono, inset, radius, sm, ai) = (theme.font.mono.clone(), theme.color.inset, theme.radius.card, theme.text.sm, theme.color.ai_2);
    let font = gpui::font(mono.clone());
    let (text, runs) = if settled || !typing {
        let styled = styled_code(code, Language::Kotlin, &font, cx);
        (styled.text.clone(), styled.runs.clone())
    } else {
        let colors = cx.theme().color;
        let styled = styled_code_from_lines(&highlight(code, Language::Kotlin), &font, &colors);
        let mut text = String::with_capacity(styled.text.len() + CARET.len());
        text.push_str(&styled.text);
        text.push_str(CARET);
        let mut runs = styled.runs;
        runs.push(TextRun {
            len: CARET.len(),
            font: font.clone(),
            color: ai,
            background_color: Some(ai),
            underline: None,
            strikethrough: None,
        });
        (SharedString::from(text), runs)
    };
    div()
        .id((trace.clone(), "code"))
        .overflow_x_scroll()
        .rounded(px(radius))
        .bg(inset)
        .px(sp(12.))
        .py(sp(8.))
        .font_family(mono)
        .text_size(px(sm.size))
        .line_height(px(20.))
        .whitespace_nowrap()
        .child(web_text(StyledText::new(text).with_runs(runs)))
}
