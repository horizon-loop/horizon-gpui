//! `ToolRun` and `ToolRunGroup` (web `ai/ToolRun.tsx`, GPUIX `ai/ToolRun.tsx`).
//!
//! `ToolRun`: one tool call as a raised keycap row (`hz-key h-9 rounded-hz-key px-2.5 gap-2 text-hz-base`): tool
//! icon (16, `fg-muted`), title (the AI shimmer while running), status mark (running: AI spinner 12; success: check;
//! error: error glyph; denied: ban; pending: a 6 px `fg-subtle` dot), duration (`text-hz-sm fg-subtle tabular`) and a
//! chevron that turns 90° when open. Opening shows the arguments (caps "Args", a mono `sm` key/value grid), the
//! error (`danger-tint` callout) and the result (caps "Result", a `CodeBlock` capped at 240 px: `text` plain, `code`
//! Kotlin, `diff` the diff variant, `json` JSON), or "No details.".
//!
//! `ToolRunGroup`: a "Used N tools" keycap chip (`h-7 rounded-full pl-2.5 pr-2 text-hz-sm font-medium`) with
//! "N in progress" (AI) and "N failed" (danger) badges, opening to the list of `ToolRun` rows (`gap-1.5 pt-0.5`).
//! Open by default while any call is pending or running.
//!
//! Open state: controlled (`open` + `on_open_change`) or uncontrolled (`default_open`, keyed element state). The
//! triggers are tab stops; Enter/Space toggle (GPUI keyboard clicks). Not ported: the height transition
//! (`hz-collapsible-motion`) and the chevron's rotation transition (both snap, as reduced-motion web stories show).

use horizon_core::sp;
use horizon_chat::look::{AiLabel, ai_spinner, format_duration, tabular};
use gpui::{
    AnyElement, App, ElementId, FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, Styled,
    Transformation, Window, div, percentage, prelude::*, px,
};
use horizon_chat::{CodeBlock, CodeVariant, ResultKind, ToolRunData, ToolRunStatus};
use horizon_core::components::text::web_text;
use horizon_core::components::{Badge, BadgeSize, Icon, IconName, Text, TextSize, icon_svg};
use horizon_core::{ActiveTheme, Surface, Theme, Tone, interaction, motion};
use horizon_text::Language;
use std::rc::Rc;

type OpenHandler = Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>;

/// Web `TOOL_ICON` (default: the wrench).
pub fn tool_icon(tool: &str) -> IconName {
    match tool {
        "read_file" => IconName::FileText,
        "edit_file" => IconName::Edit,
        "bash" => IconName::Terminal,
        "search" => IconName::Search,
        "web" => IconName::Globe,
        _ => IconName::Tool,
    }
}

/// Web `STATUS_TEXT`.
pub fn tool_status_text(status: ToolRunStatus) -> &'static str {
    match status {
        ToolRunStatus::Pending => "Queued",
        ToolRunStatus::Running => "Running",
        ToolRunStatus::Success => "Done",
        ToolRunStatus::Error => "Failed",
        ToolRunStatus::Denied => "Denied",
    }
}

/// Web `RESULT_LANGUAGE`.
fn result_language(kind: ResultKind) -> Language {
    match kind {
        ResultKind::Text => Language::Plain,
        ResultKind::Code => Language::Kotlin,
        ResultKind::Diff => Language::Diff,
        ResultKind::Json => Language::Json,
    }
}

/// Open state shared by both disclosures: controlled value, else keyed element state seeded with `default`.
fn open_state(
    id: &ElementId,
    open: Option<bool>,
    default: bool,
    on_change: Option<OpenHandler>,
    window: &mut Window,
    cx: &mut App,
) -> (bool, Rc<dyn Fn(&mut Window, &mut App)>) {
    let local = window.use_keyed_state((id.clone(), "open"), cx, |_, _| default);
    let is_open = open.unwrap_or_else(|| *local.read(cx));
    let controlled = open.is_some();
    let toggle = Rc::new(move |window: &mut Window, cx: &mut App| {
        let next = !is_open;
        if !controlled {
            local.update(cx, |v, cx| {
                *v = next;
                cx.notify();
            });
        }
        if let Some(handler) = &on_change {
            handler(&next, window, cx);
        }
    });
    (is_open, toggle)
}

fn chevron(open: bool, color: Hsla) -> impl IntoElement {
    icon_svg(IconName::ChevronRight, px(14.))
        .flex_none()
        .text_color(color)
        .when(open, |svg| svg.with_transformation(Transformation::rotate(percentage(0.25))))
}

fn status_mark(id: ElementId, status: ToolRunStatus, animated: bool, theme: &Theme) -> AnyElement {
    let c = &theme.color;
    match status {
        ToolRunStatus::Running => ai_spinner(id, 12., animated, theme),
        ToolRunStatus::Success => Icon::new(IconName::Check).size(sp(14.)).color(Tone::Success.colors(theme).fg).into_any_element(),
        ToolRunStatus::Error => Icon::new(IconName::Error).size(sp(14.)).color(Tone::Danger.colors(theme).fg).into_any_element(),
        ToolRunStatus::Denied => Icon::new(IconName::Ban).size(sp(14.)).color(Tone::Neutral.colors(theme).fg).into_any_element(),
        ToolRunStatus::Pending => div().size(sp(6.)).flex_none().rounded_full().bg(c.fg_subtle).into_any_element(),
    }
}

#[derive(IntoElement)]
pub struct ToolRun {
    id: ElementId,
    call: ToolRunData,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenHandler>,
    animated: bool,
}

impl ToolRun {
    pub fn new(id: impl Into<ElementId>, call: ToolRunData) -> Self {
        ToolRun { id: id.into(), call, open: None, default_open: false, on_open_change: None, animated: true }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_open_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Spinner and shimmer while running. Default true; off shows their resting frames (no frames).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

impl RenderOnce for ToolRun {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ToolRun { id, call, open, default_open, on_open_change, animated } = self;
        let animated = animated && !motion::reduced(cx);
        let (is_open, toggle) = open_state(&id, open, default_open, on_open_change, window, cx);
        let trigger_id: ElementId = (id.clone(), "trigger").into();
        let focus = interaction::focus(&trigger_id, window, cx);
        let (base_size, base_line) = {
            let t = &cx.theme().text;
            (t.base.size, t.base.line_height)
        };
        let label = if call.status == ToolRunStatus::Running {
            div()
                .flex()
                .min_w_0()
                .flex_1()
                // optical: 1px slack, GPUI measures text wider than CSS; avoids ellipsis
                .mr(sp(-1.))
                .child(AiLabel::new((id.clone(), "label"), call.label(), base_size, base_line).truncate(true).animated(animated))
                .into_any_element()
        } else {
            // 1 px slack: GPUI measures the line a fraction wider than CSS, and a label that exactly fits on the web
            // (`./build test --only InvoiceServiceTest` in a 379 px story) would be ellipsized here.
            // optical: 1px slack, GPUI measures text wider than CSS; avoids ellipsis
            div().min_w_0().flex_1().mr(sp(-1.)).truncate().child(web_text(call.label())).into_any_element()
        };
        // Arg keys share one column (web `grid-cols-[auto_minmax(0,1fr)]`): its width is the widest key.
        let key_width = (!call.args.is_empty()).then(|| {
            let theme = cx.theme();
            let mut style = window.text_style();
            style.font_family = theme.font.mono.clone();
            let size = px(theme.text.sm.size);
            call.args
                .iter()
                .map(|(k, _)| {
                    let run = style.to_run(k.len());
                    window.text_system().shape_line(k.clone(), size, &[run], None).width
                })
                .fold(px(0.), |a, b| a.max(b))
                .ceil()
        });
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let radius = theme.radius.key;
        let mark = status_mark((id.clone(), "mark").into(), call.status, animated, theme);

        let trigger_base = div()
            .id(trigger_id)
            .flex()
            .h(sp(36.))
            .w_full()
            .min_w_0()
            .items_center()
            .gap(sp(8.))
            .px(sp(10.))
            .text_size(px(base_size))
            .line_height(px(base_line))
            .text_color(c.fg)
            .cursor_pointer()
            .track_focus(&focus.handle)
            .on_click({
                let toggle = toggle.clone();
                move |_, window, cx| toggle(window, cx)
            });
        let trigger = Surface::on(trigger_base, theme.depth.key.clone(), radius)
            .height(36.)
            .hover_overlay(c.hover)
            .active_depth(&theme.depth.key_down, true)
            .focus_ring(focus.visible.then_some(c.focus_ring))
            .child(Icon::new(tool_icon(&call.tool)).size(sp(16.)).color(c.fg_muted))
            .child(label)
            .child(mark)
            .when_some(call.duration_ms, |this, ms| {
                this.child(
                    div()
                        .flex_none()
                        .text_size(px(t.sm.size))
                        .line_height(px(t.sm.line_height))
                        .text_color(c.fg_subtle)
                        .font_features(tabular())
                        .child(web_text(format_duration(ms))),
                )
            })
            .child(chevron(is_open, c.fg_subtle));

        let content = is_open.then(|| {
            let heading = |text: &'static str| Text::new(text).size(TextSize::Xs).caps().tracking(0.12).color(c.fg_subtle);
            let mut body = div().flex().flex_col().gap(sp(10.)).p(sp(4.));
            let mut empty = true;
            if let Some(key_width) = key_width {
                empty = false;
                body = body.child(
                    div().flex().flex_col().gap(sp(4.)).child(heading("Args")).child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(sp(2.))
                            .font_family(theme.font.mono.clone())
                            .text_size(px(t.sm.size))
                            .line_height(px(t.sm.line_height))
                            .children(call.args.iter().map(|(k, v)| {
                                div()
                                    .flex()
                                    .gap(sp(12.))
                                    .child(div().w(key_width).flex_none().text_color(c.fg_muted).child(web_text(k.clone())))
                                    .child(div().min_w_0().flex_1().text_color(c.fg).child(web_text(v.clone())))
                            })),
                    ),
                );
            }
            if let Some(error) = call.error.clone() {
                empty = false;
                let danger = Tone::Danger.colors(theme);
                body = body.child(
                    div()
                        .rounded(px(theme.radius.field))
                        .bg(danger.tint)
                        .px(sp(12.))
                        .py(sp(8.))
                        .text_size(px(t.sm.size))
                        .line_height(px(t.sm.line_height))
                        .text_color(danger.tint_fg)
                        .child(web_text(error)),
                );
            }
            if let Some(result) = call.result.clone().filter(|r| !r.is_empty()) {
                empty = false;
                body = body.child(
                    div().flex().flex_col().gap(sp(4.)).child(heading("Result")).child(
                        CodeBlock::new((id.clone(), "result"), result)
                            .language(result_language(call.result_kind))
                            .variant(if call.result_kind == ResultKind::Diff { CodeVariant::Diff } else { CodeVariant::Code })
                            .max_height(px(240.))
                            .label("Result"),
                    ),
                );
            }
            if empty {
                body = body.child(
                    div()
                        .text_size(px(t.sm.size))
                        .line_height(px(t.sm.line_height))
                        .text_color(c.fg_muted)
                        .child(web_text("No details.")),
                );
            }
            body
        });

        div().flex().flex_col().gap(sp(6.)).font_family(theme.font.sans.clone()).child(trigger).children(content)
    }
}

#[derive(IntoElement)]
pub struct ToolRunGroup {
    id: ElementId,
    calls: Vec<ToolRunData>,
    open: Option<bool>,
    default_open: Option<bool>,
    on_open_change: Option<OpenHandler>,
    animated: bool,
}

impl ToolRunGroup {
    pub fn new(id: impl Into<ElementId>, calls: impl IntoIterator<Item = ToolRunData>) -> Self {
        ToolRunGroup {
            id: id.into(),
            calls: calls.into_iter().collect(),
            open: None,
            default_open: None,
            on_open_change: None,
            animated: true,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Default: open while any call is pending or running.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = Some(open);
        self
    }

    pub fn on_open_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

impl RenderOnce for ToolRunGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ToolRunGroup { id, calls, open, default_open, on_open_change, animated } = self;
        let active =
            calls.iter().filter(|c| matches!(c.status, ToolRunStatus::Running | ToolRunStatus::Pending)).count();
        let failed = calls.iter().filter(|c| c.status == ToolRunStatus::Error).count();
        let (is_open, toggle) = open_state(&id, open, default_open.unwrap_or(active > 0), on_open_change, window, cx);
        let trigger_id: ElementId = (id.clone(), "trigger").into();
        let focus = interaction::focus(&trigger_id, window, cx);
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let label = format!("Used {} {}", calls.len(), if calls.len() == 1 { "tool" } else { "tools" });
        let base = div()
            .id(trigger_id)
            .flex()
            .flex_none()
            .h(sp(28.))
            .items_center()
            .gap(sp(6.))
            .pl(sp(10.))
            .pr(sp(8.))
            .text_size(px(t.sm.size))
            .line_height(px(t.sm.line_height))
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.fg)
            .cursor_pointer()
            .track_focus(&focus.handle)
            .on_click(move |_, window, cx| toggle(window, cx));
        let trigger = Surface::on(base, theme.depth.key.clone(), 14.)
            .height(28.)
            .hover_overlay(c.hover)
            .active_depth(&theme.depth.key_down, true)
            .focus_ring(focus.visible.then_some(c.focus_ring))
            .child(Icon::new(IconName::Tool).size(sp(14.)).color(c.fg_muted))
            .child(label)
            .child(chevron(is_open, c.fg_subtle));
        let list = is_open.then(|| {
            div().flex().flex_col().gap(sp(6.)).pt(sp(2.)).children(
                calls.iter().map(|call| ToolRun::new((id.clone(), call.id.clone()), call.clone()).animated(animated)),
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(sp(6.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(sp(6.))
                    .child(trigger)
                    .when(active > 0, |this| {
                        this.child(Badge::new(format!("{active} in progress")).tone(Tone::Ai).size(BadgeSize::Sm))
                    })
                    .when(failed > 0, |this| {
                        this.child(Badge::new(format!("{failed} failed")).tone(Tone::Danger).size(BadgeSize::Sm))
                    }),
            )
            .children(list)
    }
}
