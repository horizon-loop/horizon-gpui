//! `PlanChecklist` (web `ai/PlanChecklist.tsx`, GPUIX `ai/PlanChecklist.tsx`): a plan as a checklist: a progress
//! header ("N of M", a 2px bar, AI-toned while a step is active), then rows (or horizontal capsules) with a round
//! status mark per step. Children nest one level under a 1px `line-strong` rail.
//!
//! Marks: done is a green disc with the drawn check (stroke 3.5 in a 24 box, one path), active the AI spinner, failed
//! the danger error glyph, skipped a ringed minus, pending an empty ring. The active label is the AI shimmer.
//! With `on_toggle` each row is a button that reports its id (hover `hover-2`, Enter/Space, focus ring).
//! Not ported: the mark entrance (`hz-animate-pop-in`, the check drawing in): reduced-motion web stories show the
//! settled marks, which is what this paints.

use horizon_core::sp;
use crate::marks::check_mark;
use horizon_chat::look::{AiLabel, ai_spinner, tabular};
use gpui::{
    AnyElement, App, ElementId, FontWeight, Hsla, IntoElement, ParentElement, Refineable, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::*, px,
};
use horizon_chat::{PlanItem, PlanStatus};
use horizon_core::components::text::web_text;
use horizon_core::components::{Icon, IconName};
use horizon_core::{ActiveTheme, Theme, Tone, interaction, motion};
use horizon_feedback::{ProgressBar, ProgressSize, ProgressTone};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PlanVariant {
    #[default]
    List,
    Capsules,
}

type ToggleHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct PlanChecklist {
    id: ElementId,
    items: Vec<PlanItem>,
    title: SharedString,
    variant: PlanVariant,
    on_toggle: Option<ToggleHandler>,
    animated: bool,
    style: StyleRefinement,
}

impl PlanChecklist {
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = PlanItem>) -> Self {
        PlanChecklist {
            id: id.into(),
            items: items.into_iter().collect(),
            title: "Plan".into(),
            variant: PlanVariant::List,
            on_toggle: None,
            animated: true,
            style: StyleRefinement::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn variant(mut self, variant: PlanVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Makes each row a button that reports its id. The host decides what a toggle means.
    pub fn on_toggle(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    /// Spinner and shimmer of the active step. Default true; off shows their resting frames (no frames).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

impl Styled for PlanChecklist {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Web `STATUS_TEXT` (screen-reader prefix; exposed for hosts and tests).
pub fn plan_status_text(status: PlanStatus) -> &'static str {
    match status {
        PlanStatus::Pending => "Pending",
        PlanStatus::Active => "In progress",
        PlanStatus::Done => "Done",
        PlanStatus::Skipped => "Skipped",
        PlanStatus::Failed => "Failed",
    }
}

/// Web `Mark`: `md` 20 px box / 12 px glyph, `sm` 16 / 10.
fn mark(id: ElementId, status: PlanStatus, md: bool, animated: bool, theme: &Theme) -> AnyElement {
    let (boxed, glyph) = if md { (20., 12.) } else { (16., 10.) };
    let c = &theme.color;
    let ringed = || div().size(px(boxed)).flex().items_center().justify_center().rounded_full().border_1().border_color(c.line_strong);
    let inner = match status {
        PlanStatus::Done => div()
            .size(px(boxed))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(c.success)
            .child(check_mark(glyph, c.on_fill))
            .into_any_element(),
        PlanStatus::Active => ai_spinner(id, if md { 16. } else { 14. }, animated, theme),
        PlanStatus::Failed => Icon::new(IconName::Error).size(px(boxed)).color(Tone::Danger.colors(theme).fg).into_any_element(),
        PlanStatus::Skipped => {
            ringed().text_color(c.fg_subtle).child(Icon::new(IconName::Minus).size(px(glyph))).into_any_element()
        }
        PlanStatus::Pending => ringed().into_any_element(),
    };
    div().size(px(boxed)).flex_none().flex().items_center().justify_center().child(inner).into_any_element()
}

/// Web `LABEL` colours (active is the shimmer).
fn label_color(status: PlanStatus, theme: &Theme) -> Hsla {
    let c = &theme.color;
    match status {
        PlanStatus::Pending => c.fg_muted,
        PlanStatus::Skipped => c.fg_subtle,
        _ => c.fg,
    }
}

struct Ctx {
    root: ElementId,
    on_toggle: Option<ToggleHandler>,
    animated: bool,
}

fn row(item: &PlanItem, depth: usize, ctx: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let row_id: ElementId = (ctx.root.clone(), SharedString::from(format!("row-{}", item.id))).into();
    let focus = ctx.on_toggle.as_ref().map(|_| interaction::focus(&row_id, window, cx));
    let (base, base_line, sm, sm_line) = {
        let t = &cx.theme().text;
        (t.base.size, t.base.line_height, t.sm.size, t.sm.line_height)
    };
    let label = if item.status == PlanStatus::Active {
        AiLabel::new((row_id.clone(), "label"), item.label.clone(), base, base_line).animated(ctx.animated).into_any_element()
    } else {
        let color = label_color(item.status, cx.theme());
        div()
            .text_color(color)
            .when(item.status == PlanStatus::Skipped, |this| this.line_through())
            .child(web_text(item.label.clone()))
            .into_any_element()
    };
    let theme = cx.theme();
    let c = &theme.color;
    let mark = mark((row_id.clone(), "mark").into(), item.status, true, ctx.animated, theme);
    let body = div()
        .id(row_id.clone())
        .relative()
        .flex()
        .w_full()
        .min_w_0()
        .items_start()
        .gap(sp(10.))
        .rounded(px(theme.radius.key))
        .py(sp(4.))
        .when(depth > 0, |this| this.pl(sp(4.)))
        .text_size(px(base))
        .line_height(px(base_line))
        // web: mt-px
        .child(div().mt(sp(1.)).flex_none().child(mark))
        .child(
            // 1 px slack on the right: GPUI's line wrapper sums unkerned advances where CSS fits kerned text, so a
            // label that fits its column to the fraction (the web story boxes shrink-wrap to it) would wrap here.
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .flex_1()
                // optical: 1px slack, GPUI measures text wider than CSS; avoids early wrap
                .mr(sp(-1.))
                .child(label)
                .when_some(item.detail.clone(), |this, detail| {
                    this.child(
                        div().text_size(px(sm)).line_height(px(sm_line)).text_color(c.fg_muted).child(web_text(detail)),
                    )
                }),
        );
    let body = match (&ctx.on_toggle, focus) {
        (Some(handler), Some(focus)) => {
            let handler = handler.clone();
            let id = item.id.clone();
            let hover = c.hover_2;
            let radius = theme.radius.key;
            let ring = focus.visible.then_some(c.focus_ring);
            body.track_focus(&focus.handle)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, window, cx| handler(&id, window, cx))
                .when_some(ring, |this, color| this.child(interaction::focus_ring(radius, color)))
                .into_any_element()
        }
        _ => body.into_any_element(),
    };
    let rail = c.line_strong;
    let children: Vec<AnyElement> = item.children.iter().map(|child| row(child, depth + 1, ctx, window, cx)).collect();
    div()
        .flex()
        .flex_col()
        .child(body)
        .when(!children.is_empty(), |this| {
            this.child(div().ml(sp(10.)).flex().flex_col().border_l_1().border_color(rail).pl(sp(12.)).children(children))
        })
        .into_any_element()
}

/// Web `PILL` colours: (fill, text).
fn pill_colors(status: PlanStatus, theme: &Theme) -> (Hsla, Hsla) {
    let c = &theme.color;
    let tint = |tone: Tone| {
        let t = tone.colors(theme);
        (t.tint, t.tint_fg)
    };
    match status {
        PlanStatus::Pending => (c.hover_2, c.fg_muted),
        PlanStatus::Active => tint(Tone::Ai),
        PlanStatus::Done => tint(Tone::Success),
        PlanStatus::Skipped => (c.hover_2, c.fg_subtle),
        PlanStatus::Failed => tint(Tone::Danger),
    }
}

fn capsule(item: &PlanItem, ctx: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let cap_id: ElementId = (ctx.root.clone(), SharedString::from(format!("cap-{}", item.id))).into();
    let focus = ctx.on_toggle.as_ref().map(|_| interaction::focus(&cap_id, window, cx));
    let (sm, sm_line) = {
        let t = &cx.theme().text;
        (t.sm.size, t.sm.line_height)
    };
    let label = if item.status == PlanStatus::Active {
        AiLabel::new((cap_id.clone(), "label"), item.label.clone(), sm, sm_line)
            .truncate(true)
            .animated(ctx.animated)
            .into_any_element()
    } else {
        div()
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .when(item.status == PlanStatus::Skipped, |this| this.line_through())
            .child(web_text(item.label.clone()))
            .into_any_element()
    };
    let theme = cx.theme();
    let (fill, fg) = pill_colors(item.status, theme);
    let mark = mark((cap_id.clone(), "mark").into(), item.status, false, ctx.animated, theme);
    let base = div()
        .id(cap_id)
        .relative()
        .flex()
        .flex_none()
        .h(sp(28.))
        .max_w(sp(256.))
        .items_center()
        .gap(sp(6.))
        .rounded_full()
        .pl(sp(8.))
        .pr(sp(12.))
        .bg(fill)
        .text_color(fg)
        .text_size(px(sm))
        .line_height(px(sm_line))
        .child(mark)
        .child(label);
    match (&ctx.on_toggle, focus) {
        (Some(handler), Some(focus)) => {
            let handler = handler.clone();
            let id = item.id.clone();
            let ring = focus.visible.then_some(theme.color.focus_ring);
            // `hover:brightness-95`: the fill scaled to 95% brightness.
            let dimmed = Hsla { l: fill.l * 0.95, ..fill };
            base.track_focus(&focus.handle)
                .cursor_pointer()
                .hover(move |s| s.bg(dimmed))
                .on_click(move |_, window, cx| handler(&id, window, cx))
                .when_some(ring, |this, color| this.child(interaction::focus_ring(14., color)))
                .into_any_element()
        }
        _ => base.into_any_element(),
    }
}

impl RenderOnce for PlanChecklist {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let PlanChecklist { id, items, title, variant, on_toggle, animated, style } = self;
        let animated = animated && !motion::reduced(cx);
        let resolved = items.iter().filter(|i| matches!(i.status, PlanStatus::Done | PlanStatus::Skipped)).count();
        let live = items.iter().any(|i| i.status == PlanStatus::Active);
        let ctx = Ctx { root: id.clone(), on_toggle, animated };
        let body: Vec<AnyElement> = match variant {
            PlanVariant::List => items.iter().map(|item| row(item, 0, &ctx, window, cx)).collect(),
            PlanVariant::Capsules => items.iter().map(|item| capsule(item, &ctx, window, cx)).collect(),
        };
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let mut root = div();
        root.style().refine(&style);
        root.flex()
            .flex_col()
            .gap(sp(10.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(sp(6.))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(sp(12.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(sp(6.))
                                    .text_size(px(t.base.size))
                                    .line_height(px(t.base.line_height))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.fg)
                                    .child(Icon::new(IconName::ListChecks).size(sp(16.)).color(c.fg_muted))
                                    .child(web_text(title)),
                            )
                            .child(
                                // `items-baseline`: the title's baseline is its icon's bottom edge (an svg has no
                                // text baseline), 17 px down; the 12/16 count's is 12.4 px down; the browser rounds the row to 21 px, so
                                // the count sits 5 px lower.
                                div()
                                    // optical: 5px drop matches the web's baseline alignment (see above)
                                    .mt(sp(5.))
                                    .text_size(px(t.sm.size))
                                    .line_height(px(t.sm.line_height))
                                    .text_color(c.fg_muted)
                                    .font_features(tabular())
                                    .child(web_text(format!("{resolved} of {}", items.len()))),
                            ),
                    )
                    .child(
                        ProgressBar::new((id.clone(), "progress"))
                            .size(ProgressSize::Xs)
                            .tone(if live { ProgressTone::Ai } else { ProgressTone::Ink })
                            .value(resolved as f32)
                            .max(items.len().max(1) as f32)
                            .show_value(false)
                            .animated(animated),
                    ),
            )
            .child(match variant {
                PlanVariant::List => div().flex().flex_col().children(body),
                PlanVariant::Capsules => div().flex().flex_wrap().gap(sp(6.)).children(body),
            })
    }
}
