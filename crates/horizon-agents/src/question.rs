//! `Question` (web `ai/Question.tsx`, "Compact rows"): a question for the user with one answer (radio rows) or
//! several (checkbox rows). Each option opens to its gains and costs, the recommendation is starred, Other takes free
//! text and Tell me more asks the agent before the user picks. Send answers it, the thread under it carries the
//! conversation, and an answered question collapses to its answer.
//!
//! Look (desktop / narrow, under 512 px of its own width): card `surface`, `shadow-1` + 1 px `line-soft` ring, radius
//! `card`, padding 16 / 14, gap 12. Header gap 10: status mark 18 (open: dashed 1.5 `line-strong` ring; answered:
//! `success` fill with a 12 check), title 14/20 600, description 12/16 `fg-muted`, chevron 24. Options: one list with
//! a 1 px `line` ring, rows split by `line` hairlines, the picked row `accent` 7% ([`option_row`], shared with
//! [`crate::DecisionCard`]). Other: a field well in its row; Tell me more: a pill. Footer: status line 11 `fg-subtle`
//! and Send (26 / 36 high). Conversation: a hairline, the "Conversation" caption, the replies, the reply field.
//!
//! **Stateful** (an entity): it owns the value, the open row, the Other field and the reply field. Controlled through
//! the setters ([`Question::set_value`], [`Question::set_status`], [`Question::set_thread`], ...): the user's change
//! shows at once and reports through the callbacks; the host's next `set_*` wins. Keys: arrows move between the
//! answers of a single-answer question (and pick them); Cmd/Ctrl+Enter sends from anywhere in the card.

use horizon_core::sp;
use crate::decision_card::Effort;
use crate::thread::{ReplyField, ReplyFieldEvent, ThreadReply, ai_text, inline_text, thread_messages};
use gpui::{
    AnyElement, App, AppContext, Context, ElementId, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, ParentElement, Render, SharedString, Stateful, Styled, Subscription, WeakEntity, Window, canvas, div,
    prelude::*, px, relative,
};
use horizon_chat::look::{Edge, elevation_with_ring, hairline, ring};
use horizon_core::components::text::{exact_line_with, web_text};
use horizon_core::components::{Button, ButtonVariant, Icon, IconName, Text, TextSize};
use horizon_core::infra::field::{TextField, TextFieldEvent};
use horizon_core::{ActiveTheme, Size, Theme, interaction};
use std::rc::Rc;

/// Value id of the Other answer.
pub const OTHER: &str = "other";
/// Value id of Tell me more.
pub const MORE: &str = "more";
/// The Tell me more field's default placeholder.
pub const MORE_PLACEHOLDER: &str = "What should the agent explain?";
/// The send button's default label.
pub const SUBMIT_LABEL: &str = "Send answer";
/// Narrow layout below this width of the card itself (web `@max-[32rem]`).
pub const NARROW_BELOW: f32 = 512.;

/// One answer (web `QuestionOption`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuestionOption {
    pub id: SharedString,
    pub label: SharedString,
    /// One line: beside the label while the row is closed, above the trade-offs once it is open.
    pub description: Option<SharedString>,
    /// Listed under Gains when the row is open.
    pub pros: Vec<SharedString>,
    /// Listed under Costs when the row is open.
    pub cons: Vec<SharedString>,
    pub recommended: bool,
    pub effort: Option<Effort>,
    /// A footnote after the effort (`inline code` in backticks).
    pub detail: Option<SharedString>,
}

impl QuestionOption {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        QuestionOption { id: id.into(), label: label.into(), ..Default::default() }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn pros(mut self, pros: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.pros = pros.into_iter().map(Into::into).collect();
        self
    }

    pub fn cons(mut self, cons: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.cons = cons.into_iter().map(Into::into).collect();
        self
    }

    pub fn recommended(mut self, recommended: bool) -> Self {
        self.recommended = recommended;
        self
    }

    pub fn effort(mut self, effort: Effort) -> Self {
        self.effort = Some(effort);
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Whether the row opens (web `hasDetails`).
    pub fn has_details(&self) -> bool {
        self.description.is_some() || !self.pros.is_empty() || !self.cons.is_empty() || self.effort.is_some() || self.detail.is_some()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum QuestionStatus {
    #[default]
    Open,
    /// Send busy, inputs locked.
    Sending,
    /// Collapsed to the answer.
    Answered,
}

/* ------------------------------------------------ shared pieces */

/// A probe that reports its parent's width after layout: `apply` stores it and says whether the view must redraw
/// (narrow layouts are container queries on the web).
pub(crate) fn width_probe<T: 'static>(entity: WeakEntity<T>, apply: fn(&mut T, f32) -> bool) -> impl IntoElement {
    canvas(
        move |bounds, _, cx| {
            let width = f32::from(bounds.size.width);
            entity
                .update(cx, |this, cx| {
                    if apply(this, width) {
                        cx.notify();
                    }
                })
                .ok();
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

/// A 24 px round ghost button with a 14 px icon (`fg-subtle`, hover `hover` + `fg`): chevrons, the send arrow.
pub(crate) fn round_icon(id: ElementId, icon: IconName, window: &mut Window, cx: &mut App) -> Stateful<gpui::Div> {
    let focus = interaction::focus(&id, window, cx);
    let theme = cx.theme();
    let (subtle, hover, fg, ring_color) = (theme.color.fg_subtle, theme.color.hover, theme.color.fg, theme.color.focus_ring);
    div()
        .id(id)
        .relative()
        .size(sp(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .text_color(subtle)
        .cursor_pointer()
        .hover(move |s| s.bg(hover).text_color(fg))
        .track_focus(&focus.handle)
        .child(Icon::new(icon).size(sp(14.)))
        .when(focus.visible, |this| this.child(interaction::focus_ring(12., ring_color)))
}

/// The pick mark: a radio dot or a checkbox, ink-filled when on, a well otherwise (web `Mark`).
pub(crate) fn mark(on: bool, multiple: bool, theme: &Theme) -> gpui::Div {
    let c = &theme.color;
    let ink = theme.depth.ink.face.background().unwrap_or_else(|| c.ink.into());
    let base = div().relative().size(sp(16.)).flex_none().flex().items_center().justify_center();
    let base = if multiple { base.rounded(px(theme.radius.chip)) } else { base.rounded_full() };
    match (on, multiple) {
        (true, true) => base.bg(ink).text_color(c.on_ink).child(Icon::new(IconName::Check).size(sp(12.))),
        (true, false) => base.bg(ink).child(div().size(sp(6.)).rounded_full().bg(c.on_ink)),
        (false, _) => base.bg(c.well).shadow(theme.depth.well.box_shadows()),
    }
}

/// The open row's body (web `TradeOffs`): description, the Gains / Costs box, the effort footnote.
fn trade_offs(o: &QuestionOption, narrow: bool, theme: &Theme) -> gpui::Div {
    let c = &theme.color;
    let t = &theme.text;
    let notes = !o.pros.is_empty() || !o.cons.is_empty();
    let foot: Vec<&str> =
        o.effort.map(Effort::label).into_iter().chain(o.detail.as_ref().map(|d| d.as_ref())).collect();
    let column = |caption: &'static str, items: &[SharedString], pro: bool| {
        if items.is_empty() {
            return div().flex_1().min_w_0();
        }
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            // The inline caption sits on the baseline of its block's 18 px line box (the column's inherited 13/18
            // Inter: 14 below the top), so its 14 px box starts 3 down.
            .child(
                div()
                    .h(sp(18.))
                    // web: the caption's baseline at 14 in the 18 px line box
                    .pt(sp(3.))
                    .child(Text::new(caption).size(TextSize::Xs).caps().tracking(0.12).color(c.fg_subtle)),
            )
            .child(div().mt(sp(4.)).flex().flex_col().gap(sp(4.)).children(items.iter().map(|item| {
                let icon = if pro {
                    Icon::new(IconName::Check).size(sp(14.)).color(c.success)
                } else {
                    Icon::new(IconName::Minus).size(sp(14.)).color(c.fg_subtle)
                };
                div()
                    .flex()
                    .gap(sp(6.))
                    .text_size(px(t.sm.size))
                    .line_height(px(t.sm.line_height))
                    .text_color(c.fg)
                    // optical: web `mt-px` on the 14 px icon against the 16 px line
                    .child(div().flex_none().mt(sp(1.)).child(icon))
                    .child(div().min_w_0().flex_1().child(web_text(item.clone())))
            })))
    };
    div()
        .flex()
        .flex_col()
        .gap(sp(8.))
        .pb(sp(12.))
        .pr(sp(12.))
        // web: `pl-[38px]` lines the body up with the label (12 + 16 mark + 10 gap)
        .pl(sp(if narrow { 12. } else { 38. }))
        .when_some(o.description.clone(), |this, d| {
            this.child(
                div().text_size(px(t.sm.size)).line_height(px(t.sm.line_height)).text_color(c.fg).child(web_text(d)),
            )
        })
        .when(notes, |this| {
            this.child(
                div()
                    .flex()
                    .when(narrow, |d| d.flex_col().gap(sp(8.)))
                    .when(!narrow, |d| d.gap(sp(12.)))
                    .rounded(px(theme.radius.key))
                    .bg(c.panel)
                    .shadow(vec![ring(1., c.line_soft)])
                    .px(sp(12.))
                    .py(sp(10.))
                    .child(column("Gains", &o.pros, true))
                    .child(column("Costs", &o.cons, false)),
            )
        })
        .when(!foot.is_empty(), |this| {
            this.child(
                div()
                    .text_size(px(t.xs.size))
                    .line_height(px(t.xs.line_height))
                    .text_color(c.fg_subtle)
                    .child(web_text(inline_text(&foot.join(" · "), true, t.xs.size, c.fg_subtle, theme))),
            )
        })
}

/// What one [`option_row`] shows and does.
pub(crate) struct Row {
    pub id: ElementId,
    pub on: bool,
    pub multiple: bool,
    pub disabled: bool,
    pub open: bool,
    pub narrow: bool,
    pub first: bool,
    pub last: bool,
    pub on_pick: Rc<dyn Fn(&mut Window, &mut App)>,
    pub on_open: Rc<dyn Fn(bool, &mut Window, &mut App)>,
}

/// One answer row, shared by Question and DecisionCard (web `OptionRow`): the whole header picks; the mark, label,
/// star and description; "Your pick" on the open picked row; a chevron when the option has details; the trade-offs
/// while open. Returns the row and the header's focus handle (the tab stop the arrow keys move between).
pub(crate) fn option_row(o: &QuestionOption, row: Row, window: &mut Window, cx: &mut App) -> (AnyElement, FocusHandle) {
    let Row { id, on, multiple, disabled, open, narrow, first, last, on_pick, on_open } = row;
    let header_id: ElementId = (id.clone(), "pick").into();
    let focus = interaction::focus(&header_id, window, cx);
    let details = o.has_details();
    let chevron = details.then(|| {
        let on_open = on_open.clone();
        round_icon((id.clone(), "toggle").into(), if open { IconName::ChevronUp } else { IconName::ChevronDown }, window, cx)
            .mr(sp(-4.)) // optical: web `-mr-1`, the round button sits into the row's padding
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_open(!open, window, cx);
            })
    });
    let star = o.recommended.then(|| {
        let text = if narrow { "★" } else { "★ Recommended" };
        let size = cx.theme().text.sm.size;
        ai_text(text.into(), size, FontWeight::MEDIUM, window, cx)
    });
    // The label at its exact advance: GPUI ceils text widths, which moves the star and description right of the web's.
    let label = exact_line_with(o.label.clone(), cx.theme().text.base.size, None, Some(FontWeight::MEDIUM), window);
    let theme = cx.theme();
    let c = &theme.color;
    let t = &theme.text;
    let radius = px(theme.radius.card);
    let header = div()
        .id(header_id)
        .relative()
        .flex()
        .min_h(px(if narrow { 48. } else { 40. }))
        .items_center()
        .gap(sp(10.))
        .px(sp(12.))
        .when(first, |d| d.rounded_t(radius))
        .when(last && !open, |d| d.rounded_b(radius))
        .when(!disabled, |d| d.cursor_pointer().track_focus(&focus.handle))
        .when(!disabled, |d| d.on_click(move |_, window, cx| on_pick(window, cx)))
        .child(mark(on, multiple, theme))
        .child(
            label
                .text_size(px(t.base.size))
                .line_height(px(t.base.line_height))
                .text_color(c.fg),
        )
        .when_some(star, |this, star| {
            this.child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(px(t.sm.size))
                    .line_height(px(t.sm.line_height))
                    .font_weight(FontWeight::MEDIUM)
                    .child(web_text(star)),
            )
        })
        .child(div().min_w_0().flex_1().when_some(o.description.clone().filter(|_| !open && !narrow), |this, d| {
            this.child(
                div()
                    .truncate()
                    .text_size(px(t.sm.size))
                    .line_height(px(t.sm.line_height))
                    .text_color(c.fg_muted)
                    .child(web_text(d)),
            )
        }))
        .when(on && open && !multiple && !narrow, |this| {
            this.child(
                div()
                    .flex_none()
                    .text_size(px(t.xs.size))
                    .line_height(px(t.xs.line_height))
                    .text_color(c.fg_subtle)
                    .child(web_text("Your pick")),
            )
        })
        .children(chevron)
        .when(focus.visible, |this| this.child(interaction::focus_ring(theme.radius.card, c.focus_ring)));
    let element = div()
        .flex()
        .flex_col()
        .when(first, |d| d.rounded_t(radius))
        .when(last, |d| d.rounded_b(radius))
        .when(on, |d| d.bg(c.accent.opacity(0.07)))
        .when(!first, |d| d.shadow(vec![hairline(Edge::Top, c.line)]))
        .child(header)
        .when(open, |this| this.child(trade_offs(o, narrow, theme)))
        .into_any_element();
    (element, focus.handle)
}

/// Moves focus between `handles` with the arrow keys and calls `pick` with the newly focused index (radio group).
pub(crate) fn arrow_step(event: &KeyDownEvent, handles: &[FocusHandle], window: &Window) -> Option<usize> {
    let k = &event.keystroke;
    if k.modifiers.alt || k.modifiers.control || k.modifiers.platform || handles.is_empty() {
        return None;
    }
    let step: isize = match k.key.as_str() {
        "down" | "right" => 1,
        "up" | "left" => -1,
        _ => return None,
    };
    let at = handles.iter().position(|h| h.is_focused(window))?;
    Some((at as isize + step).rem_euclid(handles.len() as isize) as usize)
}

/* ------------------------------------------------ Question */

type ValueHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
type TextHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type SubmitHandler = Rc<dyn Fn(&[SharedString], Option<&SharedString>, &mut Window, &mut App)>;

pub struct Question {
    id: SharedString,
    title: SharedString,
    description: Option<SharedString>,
    options: Vec<QuestionOption>,
    multiple: bool,
    allow_other: bool,
    allow_more: bool,
    value: Vec<SharedString>,
    other_text: SharedString,
    more_text: SharedString,
    more_placeholder: SharedString,
    submit_label: SharedString,
    /// Controlled lifecycle; `None`: Send answers in place.
    status: Option<QuestionStatus>,
    sent: bool,
    /// The body's open state once the user (or the answer) set it; `None`: open unless answered.
    open: Option<bool>,
    was_answered: Option<bool>,
    /// The open row; `None` until the first render picks the default.
    expanded: Option<Option<SharedString>>,
    thread: Vec<ThreadReply>,
    /// The user's replies, shown until the host's thread changes.
    echo: Vec<ThreadReply>,
    disabled: bool,
    narrow: bool,
    other_field: Option<Entity<TextField>>,
    more_field: Option<Entity<TextField>>,
    reply_field: Option<Entity<ReplyField>>,
    focus: FocusHandle,
    on_value_change: Option<ValueHandler>,
    on_other_text_change: Option<TextHandler>,
    on_more_text_change: Option<TextHandler>,
    on_submit: Option<SubmitHandler>,
    on_reply: Option<TextHandler>,
    _subscriptions: Vec<Subscription>,
}

impl Question {
    fn eid(&self) -> ElementId {
        ElementId::Name(self.id.clone())
    }

    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Question {
            id: id.into(),
            title: SharedString::default(),
            description: None,
            options: Vec::new(),
            multiple: false,
            allow_other: false,
            allow_more: false,
            value: Vec::new(),
            other_text: SharedString::default(),
            more_text: SharedString::default(),
            more_placeholder: SharedString::from(MORE_PLACEHOLDER),
            submit_label: SharedString::from(SUBMIT_LABEL),
            status: None,
            sent: false,
            open: None,
            was_answered: None,
            expanded: None,
            thread: Vec::new(),
            echo: Vec::new(),
            disabled: false,
            narrow: false,
            other_field: None,
            more_field: None,
            reply_field: None,
            focus: cx.focus_handle(),
            on_value_change: None,
            on_other_text_change: None,
            on_more_text_change: None,
            on_submit: None,
            on_reply: None,
            _subscriptions: Vec::new(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn options(mut self, options: impl IntoIterator<Item = QuestionOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    /// Checkboxes: the user may pick several options.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// An Other row with a text field; picking it puts [`OTHER`] in the value.
    pub fn allow_other(mut self, allow: bool) -> Self {
        self.allow_other = allow;
        self
    }

    /// Tell me more: an answer that asks the agent to explain first; it is the value `[MORE]`.
    pub fn allow_more(mut self, allow: bool) -> Self {
        self.allow_more = allow;
        self
    }

    /// The picked ids (plus [`OTHER`] / [`MORE`]) to start with.
    pub fn default_value(mut self, value: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.value = value.into_iter().map(Into::into).collect();
        self
    }

    pub fn default_other_text(mut self, text: impl Into<SharedString>) -> Self {
        self.other_text = text.into();
        self
    }

    /// The Tell me more field's text to start with: what the user wants explained.
    pub fn default_more_text(mut self, text: impl Into<SharedString>) -> Self {
        self.more_text = text.into();
        self
    }

    /// The Tell me more field's placeholder (default "What should the agent explain?").
    pub fn more_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.more_placeholder = placeholder.into();
        self
    }

    /// The send button's label (default "Send answer"); it reads "Ask" while Tell me more is the pick.
    pub fn submit_label(mut self, label: impl Into<SharedString>) -> Self {
        self.submit_label = label.into();
        self
    }

    /// Controls the lifecycle (sending: Send busy; answered: collapsed to the answer).
    pub fn status(mut self, status: QuestionStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// The conversation about the question, oldest first.
    pub fn thread(mut self, thread: impl IntoIterator<Item = ThreadReply>) -> Self {
        self.thread = thread.into_iter().collect();
        self
    }

    /// Whether the body starts open (default: open unless answered).
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Choices at 45% and locked.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_value_change(mut self, handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    pub fn on_other_text_change(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_other_text_change = Some(Rc::new(handler));
        self
    }

    /// Called with each edit of the Tell me more field.
    pub fn on_more_text_change(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_more_text_change = Some(Rc::new(handler));
        self
    }

    /// Called with the answer (and the Other text when Other is picked) on Send or Cmd/Ctrl+Enter.
    pub fn on_submit(
        mut self,
        handler: impl Fn(&[SharedString], Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }

    /// Shows the reply field under the thread; called with each reply.
    pub fn on_reply(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_reply = Some(Rc::new(handler));
        self
    }

    /* ---- controlled updates */

    pub fn set_value(&mut self, value: Vec<SharedString>, cx: &mut Context<Self>) {
        if self.value != value {
            self.value = value;
            cx.notify();
        }
    }

    pub fn set_other_text(&mut self, text: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.other_text != text {
            self.other_text = text.clone();
            if let Some(field) = &self.other_field {
                field.update(cx, |field, cx| field.set_value(text, window, cx));
            }
            cx.notify();
        }
    }

    pub fn set_more_text(&mut self, text: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.more_text != text {
            self.more_text = text.clone();
            if let Some(field) = &self.more_field {
                field.update(cx, |field, cx| field.set_value(text, window, cx));
            }
            cx.notify();
        }
    }

    /// The Tell me more placeholder and the send label; `None` restores each default.
    pub fn set_labels(&mut self, more_placeholder: Option<SharedString>, submit_label: Option<SharedString>, cx: &mut Context<Self>) {
        let placeholder = more_placeholder.unwrap_or(SharedString::new_static(MORE_PLACEHOLDER));
        let label = submit_label.unwrap_or(SharedString::new_static(SUBMIT_LABEL));
        if self.more_placeholder != placeholder {
            self.more_placeholder = placeholder;
            // TextField takes its placeholder at build: a new one rebuilds the field with the current text.
            self.more_field = None;
            cx.notify();
        }
        if self.submit_label != label {
            self.submit_label = label;
            cx.notify();
        }
    }

    pub fn set_status(&mut self, status: Option<QuestionStatus>, cx: &mut Context<Self>) {
        if self.status != status {
            self.status = status;
            cx.notify();
        }
    }

    /// The host's thread; the user's own replies shown so far give way to it when it changes.
    pub fn set_thread(&mut self, thread: Vec<ThreadReply>, cx: &mut Context<Self>) {
        if self.thread != thread {
            self.thread = thread;
            self.echo.clear();
            cx.notify();
        }
    }

    pub fn set_options(&mut self, options: Vec<QuestionOption>, cx: &mut Context<Self>) {
        if self.options != options {
            self.options = options;
            cx.notify();
        }
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            cx.notify();
        }
    }

    pub fn set_title(&mut self, title: SharedString, description: Option<SharedString>, cx: &mut Context<Self>) {
        if self.title != title || self.description != description {
            self.title = title;
            self.description = description;
            cx.notify();
        }
    }

    pub fn set_flags(&mut self, multiple: bool, allow_other: bool, allow_more: bool, cx: &mut Context<Self>) {
        if (self.multiple, self.allow_other, self.allow_more) != (multiple, allow_other, allow_more) {
            (self.multiple, self.allow_other, self.allow_more) = (multiple, allow_other, allow_more);
            cx.notify();
        }
    }

    /* ---- reads */

    pub fn value(&self) -> &[SharedString] {
        &self.value
    }

    pub fn other_text(&self) -> &SharedString {
        &self.other_text
    }

    pub fn more_text(&self) -> &SharedString {
        &self.more_text
    }

    /// Whether Tell me more is the pick (its field is open).
    pub fn asking(&self) -> bool {
        self.allow_more && self.picked(MORE)
    }

    /// The send button's label: "Ask" while Tell me more is the pick, else the submit label.
    pub fn send_label(&self) -> SharedString {
        if self.asking() { SharedString::new_static("Ask") } else { self.submit_label.clone() }
    }

    /// The open Tell me more field (built on the first render after the pick).
    pub fn more_field_open(&self) -> Option<&Entity<TextField>> {
        self.more_field.as_ref().filter(|_| self.asking())
    }

    /// The lifecycle now (controlled, else answered once sent).
    pub fn current_status(&self) -> QuestionStatus {
        self.status.unwrap_or(if self.sent { QuestionStatus::Answered } else { QuestionStatus::Open })
    }

    pub fn is_open(&self) -> bool {
        self.open.unwrap_or(self.current_status() != QuestionStatus::Answered)
    }

    /// The open row.
    pub fn expanded(&self) -> Option<&SharedString> {
        self.expanded.as_ref().and_then(Option::as_ref)
    }

    /// The replies shown: the host's thread and the user's replies it has not taken in yet.
    pub fn shown_thread(&self) -> Vec<ThreadReply> {
        self.thread.iter().chain(self.echo.iter()).cloned().collect()
    }

    fn locked(&self) -> bool {
        self.disabled || self.current_status() != QuestionStatus::Open
    }

    fn picked(&self, id: &str) -> bool {
        self.value.iter().any(|v| v == id)
    }

    /// Ready to send: something picked, and Other has text when it is picked.
    pub fn ready(&self) -> bool {
        !self.value.is_empty() && (!self.picked(OTHER) || !self.other_text.trim().is_empty())
    }

    /// The answer as the collapsed badge shows it.
    pub fn answer(&self) -> String {
        let mut parts: Vec<&str> = self.options.iter().filter(|o| self.picked(&o.id)).map(|o| o.label.as_ref()).collect();
        let other = self.other_text.trim();
        if self.picked(OTHER) && !other.is_empty() {
            parts.push(other);
        }
        if self.picked(MORE) {
            parts.push("Tell me more");
        }
        parts.join(", ")
    }

    /// The footer's status line (web `statusLine`).
    pub fn status_line(&self) -> String {
        let count = self.value.iter().filter(|v| v.as_ref() != MORE).count();
        if self.current_status() == QuestionStatus::Sending {
            "Sending…".into()
        } else if self.picked(MORE) {
            "Tell me more · not sent yet".into()
        } else if count == 0 {
            "Nothing picked yet".into()
        } else if self.multiple {
            format!("{count} picked")
        } else {
            format!("{count} picked · not sent yet")
        }
    }

    /* ---- actions */

    fn set_value_local(&mut self, value: Vec<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        self.value = value;
        cx.notify();
        if let Some(handler) = self.on_value_change.clone() {
            handler(&self.value, window, cx);
        }
    }

    /// Picks (or, for checkboxes, toggles) an answer, as a click on its row does.
    pub fn pick(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() {
            return;
        }
        let id = SharedString::from(id.to_owned());
        let next = if !self.multiple || id.as_ref() == MORE {
            if self.multiple && self.picked(&id) { Vec::new() } else { vec![id.clone()] }
        } else if self.picked(&id) {
            self.value.iter().filter(|v| **v != id).cloned().collect()
        } else {
            self.value.iter().filter(|v| v.as_ref() != MORE).cloned().chain([id.clone()]).collect()
        };
        if !self.multiple && self.options.iter().any(|o| o.id == id && o.has_details()) {
            self.expanded = Some(Some(id));
        }
        self.set_value_local(next, window, cx);
    }

    fn type_other(&mut self, text: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.other_text = text.clone();
        if let Some(handler) = self.on_other_text_change.clone() {
            handler(&text, window, cx);
        }
        if !text.is_empty() && !self.picked(OTHER) && !self.locked() {
            let next = if self.multiple {
                self.value.iter().filter(|v| v.as_ref() != MORE).cloned().chain([SharedString::from(OTHER)]).collect()
            } else {
                vec![SharedString::from(OTHER)]
            };
            self.set_value_local(next, window, cx);
        }
        cx.notify();
    }

    fn type_more(&mut self, text: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.more_text = text.clone();
        if let Some(handler) = self.on_more_text_change.clone() {
            handler(&text, window, cx);
        }
        cx.notify();
    }

    /// Sends the answer (nothing while locked or not ready). Uncontrolled, it answers in place.
    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() || !self.ready() {
            return;
        }
        if self.status.is_none() {
            self.sent = true;
        }
        cx.notify();
        if let Some(handler) = self.on_submit.clone() {
            let other = self.picked(OTHER).then(|| SharedString::from(self.other_text.trim().to_owned()));
            let value = self.value.clone();
            handler(&value, other.as_ref(), window, cx);
        }
    }

    /// Shows the reply at once and reports it.
    pub fn reply(&mut self, text: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.echo.push(ThreadReply::new("You", text.clone()));
        cx.notify();
        if let Some(handler) = self.on_reply.clone() {
            handler(&text, window, cx);
        }
    }

    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = Some(open);
        cx.notify();
    }

    fn set_expanded(&mut self, id: Option<SharedString>, cx: &mut Context<Self>) {
        self.expanded = Some(id);
        cx.notify();
    }

    fn other_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextField> {
        if let Some(field) = &self.other_field {
            return field.clone();
        }
        let text = self.other_text.clone();
        let field = cx.new(|cx| {
            TextField::new(SharedString::from(format!("{}-other", self.id)), window, cx)
                .placeholder("Your own answer")
                .default_value(text)
                // web: `px-2.5 text-hz-base`
                .px(sp(10.))
                .text_size(px(13.))
        });
        let subscription = cx.subscribe_in(&field, window, |this, _, event: &TextFieldEvent, window, cx| match event {
            TextFieldEvent::Change(text) => this.type_other(text.clone(), window, cx),
            TextFieldEvent::Submit(_) => this.submit(window, cx),
            TextFieldEvent::Clear => this.type_other(SharedString::default(), window, cx),
        });
        self._subscriptions.push(subscription);
        self.other_field = Some(field.clone());
        field
    }

    fn more_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextField> {
        if let Some(field) = &self.more_field {
            return field.clone();
        }
        let (text, placeholder) = (self.more_text.clone(), self.more_placeholder.clone());
        let field = cx.new(|cx| {
            TextField::new(SharedString::from(format!("{}-more-text", self.id)), window, cx)
                .placeholder(placeholder)
                .default_value(text)
                // web: `px-2.5 text-hz-base`
                .px(sp(10.))
                .text_size(px(13.))
        });
        let subscription = cx.subscribe_in(&field, window, |this, _, event: &TextFieldEvent, window, cx| match event {
            TextFieldEvent::Change(text) => this.type_more(text.clone(), window, cx),
            TextFieldEvent::Submit(_) => this.submit(window, cx),
            TextFieldEvent::Clear => this.type_more(SharedString::default(), window, cx),
        });
        self._subscriptions.push(subscription);
        self.more_field = Some(field.clone());
        field
    }

    fn reply_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<ReplyField> {
        if let Some(field) = &self.reply_field {
            return field.clone();
        }
        let id = format!("{}-reply", self.id);
        let field = cx.new(|cx| ReplyField::new(id, "Reply to the agent…", window, cx));
        let subscription = cx.subscribe_in(&field, window, |this, _, event: &ReplyFieldEvent, window, cx| {
            if let ReplyFieldEvent::Send(text) = event {
                this.reply(text.clone(), window, cx);
            }
        });
        self._subscriptions.push(subscription);
        self.reply_field = Some(field.clone());
        field
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.key == "enter" && (k.modifiers.platform || k.modifiers.control) {
            cx.stop_propagation();
            self.submit(window, cx);
        }
    }

    fn header(&mut self, answered: bool, open: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let toggle = round_icon(
            (self.eid(), "open").into(),
            if open { IconName::ChevronUp } else { IconName::ChevronDown },
            window,
            cx,
        )
        .mr(sp(-4.)) // optical: web `-mr-1`
        .when(!answered, |d| d.mt(sp(-2.))) // optical: web `-mt-0.5`, centres the chevron on the title line
        .on_click(cx.listener(move |this, _, _, cx| this.set_open(!open, cx)));
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let replies = self.thread.len() + self.echo.len();
        let status_mark = if answered {
            div()
                .size(sp(18.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(c.success)
                .text_color(c.on_fill)
                .child(Icon::new(IconName::Check).size(sp(12.)))
        } else {
            div()
                .mt(sp(1.)) // optical: web `mt-px`
                .size(sp(18.))
                .flex_none()
                .rounded_full()
                .border(px(1.5))
                .border_dashed()
                .border_color(c.line_strong)
        };
        let subtitle = if answered {
            let note = match replies {
                0 => String::new(),
                1 => " · 1 reply".into(),
                n => format!(" · {n} replies"),
            };
            Some(SharedString::from(format!("Answered{note}")))
        } else {
            self.description.clone()
        };
        let answer = self.answer();
        div()
            .flex()
            .gap(sp(10.))
            .map(|d| if answered { d.items_center() } else { d.items_start() })
            .child(status_mark)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .text_size(px(t.md.size))
                            .line_height(px(t.md.line_height))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.fg)
                            .child(web_text(self.title.clone())),
                    )
                    .when_some(subtitle, |this, s| {
                        this.child(
                            div()
                                .text_size(px(t.sm.size))
                                .line_height(px(t.sm.line_height))
                                .text_color(c.fg_muted)
                                .child(web_text(s)),
                        )
                    }),
            )
            .when(answered && !answer.is_empty(), |this| {
                let tone = (c.success_tint, c.success_fg);
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .max_w(relative(0.45))
                        .h(sp(18.))
                        .items_center()
                        .gap(sp(4.))
                        .rounded_full()
                        .bg(tone.0)
                        .px(sp(7.)) // web: `px-[7px]`
                        .text_size(px(t.xs.size))
                        .line_height(px(t.xs.line_height))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tone.1)
                        .child(Icon::new(IconName::Check).size(sp(11.)))
                        .child(div().min_w_0().truncate().child(web_text(SharedString::from(answer)))),
                )
            })
            .child(toggle)
    }

    fn choices(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let locked = self.locked();
        let narrow = self.narrow;
        let multiple = self.multiple;
        let weak = cx.entity().downgrade();
        let expanded = self.expanded().cloned();
        let count = self.options.len() + usize::from(self.allow_other);
        let mut handles = Vec::new();
        let mut rows = Vec::new();
        for (i, o) in self.options.iter().enumerate() {
            let open = o.has_details() && expanded.as_ref() == Some(&o.id);
            let (pick, toggle) = (weak.clone(), weak.clone());
            let (pick_id, toggle_id) = (o.id.clone(), o.id.clone());
            let (element, handle) = option_row(
                o,
                Row {
                    id: (self.eid(), SharedString::from(format!("option-{}", o.id))).into(),
                    on: self.value.contains(&o.id),
                    multiple,
                    disabled: locked,
                    open,
                    narrow,
                    first: i == 0,
                    last: i + 1 == count,
                    on_pick: Rc::new(move |window, cx| {
                        pick.update(cx, |this, cx| this.pick(&pick_id, window, cx)).ok();
                    }),
                    on_open: Rc::new(move |next, _, cx| {
                        let id = toggle_id.clone();
                        toggle.update(cx, |this, cx| this.set_expanded(next.then_some(id), cx)).ok();
                    }),
                },
                window,
                cx,
            );
            rows.push(element);
            handles.push(handle);
        }
        if self.allow_other {
            let field = self.other_field(window, cx);
            field.update(cx, |field, cx| field.set_disabled(locked, cx));
            let pick_id: ElementId = (self.eid(), "other-pick").into();
            let focus = interaction::focus(&pick_id, window, cx);
            handles.push(focus.handle.clone());
            let on = self.picked(OTHER);
            let theme = cx.theme();
            let c = &theme.color;
            let t = &theme.text;
            let radius = px(theme.radius.card);
            let first = self.options.is_empty();
            rows.push(
                div()
                    .flex()
                    .when(first, |d| d.rounded_t(radius))
                    .rounded_b(radius)
                    .when(on, |d| d.bg(c.accent.opacity(0.07)))
                    .when(!first, |d| d.shadow(vec![hairline(Edge::Top, c.line)]))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .min_h(px(if narrow { 48. } else { 40. }))
                            .items_center()
                            .gap(sp(10.))
                            .px(sp(12.))
                            .child(
                                div()
                                    .id(pick_id)
                                    .relative()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .gap(sp(10.))
                                    .when(!locked, |d| {
                                        d.cursor_pointer().track_focus(&focus.handle).on_click(cx.listener(
                                            |this, _, window, cx| this.pick(OTHER, window, cx),
                                        ))
                                    })
                                    .child(mark(on, multiple, theme))
                                    .child(
                                        div()
                                            .text_size(px(t.base.size))
                                            .line_height(px(t.base.line_height))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(c.fg)
                                            .child(web_text("Other")),
                                    )
                                    .when(focus.visible, |d| d.child(interaction::focus_ring(6., c.focus_ring))),
                            )
                            .child(div().min_w_0().flex_1().py(sp(4.)).child(field)),
                    )
                    .into_any_element(),
            );
        }
        let asking = self.asking();
        let more_field = asking.then(|| {
            let field = self.more_field(window, cx);
            field.update(cx, |field, cx| field.set_disabled(locked, cx));
            field
        });
        let more = self.allow_more.then(|| {
            let id: ElementId = (self.eid(), "more").into();
            let focus = interaction::focus(&id, window, cx);
            handles.push(focus.handle.clone());
            let theme = cx.theme();
            let c = &theme.color;
            let t = &theme.text;
            // The row, and under it, once picked, the field for what the user wants explained; the pick covers the
            // row only, so the field takes its own clicks (web `Question.tsx` `more`).
            let row = div()
                .id(id)
                .relative()
                .flex()
                .min_h(sp(38.)) // web: `min-h-[38px]`
                .items_center()
                .gap(sp(8.))
                .rounded_full()
                .px(sp(12.))
                .when(!locked, |d| {
                    d.cursor_pointer().track_focus(&focus.handle).on_click(cx.listener(|this, _, window, cx| this.pick(MORE, window, cx)))
                })
                .child(mark(self.picked(MORE), false, theme))
                .child(Icon::new(IconName::Chat).size(sp(14.)).color(c.fg_muted))
                // At its exact advance: GPUI ceils text widths, which moves the note a px right of the web's.
                .child(
                    exact_line_with("Tell me more".into(), t.sm.size, None, Some(FontWeight::SEMIBOLD), window)
                        .text_size(px(t.sm.size))
                        .line_height(px(t.sm.line_height))
                        .text_color(c.fg),
                )
                .when(!narrow, |d| {
                    d.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(t.sm.size))
                            .line_height(px(t.sm.line_height))
                            .text_color(c.fg_muted)
                            .child(web_text("None of these yet: the agent answers before you pick.")),
                    )
                })
                .when(focus.visible, |d| d.child(interaction::focus_ring(19., c.focus_ring)));
            div()
                .flex()
                .flex_col()
                .map(|d| if asking { d.rounded(px(theme.radius.card)) } else { d.rounded_full() })
                .bg(c.surface)
                .shadow(elevation_with_ring(theme, 1, c.line))
                .child(row)
                // web: `px-3 pb-2.5`, under the row
                .children(more_field.map(|field| div().px(sp(12.)).pb(sp(10.)).child(field)))
        });
        let theme = cx.theme();
        let c = &theme.color;
        let list = (!rows.is_empty()).then(|| {
            // `surface` under the rows: GPUI paints the ring as a spread shadow under the whole box (CSS clips it to
            // the outside), so the list needs the card's opaque fill to stay clear.
            div()
                .flex()
                .flex_col()
                .rounded(px(theme.radius.card))
                .bg(c.surface)
                .shadow(vec![ring(1., c.line)])
                .children(rows)
        });
        let handles: Rc<[FocusHandle]> = handles.into();
        let ids: Rc<[SharedString]> = self
            .options
            .iter()
            .map(|o| o.id.clone())
            .chain(self.allow_other.then(|| SharedString::from(OTHER)))
            .chain(self.allow_more.then(|| SharedString::from(MORE)))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(sp(12.))
            .when(self.disabled, |d| d.opacity(0.45))
            .when(!multiple && !locked, |d| {
                d.on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if let Some(to) = arrow_step(event, &handles, window) {
                        cx.stop_propagation();
                        window.focus(&handles[to], cx);
                        this.pick(&ids[to], window, cx);
                    }
                }))
            })
            .children(list)
            .children(more)
    }
}

impl Focusable for Question {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Question {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.current_status();
        let answered = status == QuestionStatus::Answered;
        // Answering collapses the question once (the reader may open it again).
        if self.was_answered != Some(answered) {
            if self.was_answered.is_some() && answered {
                self.open = Some(false);
            }
            self.was_answered = Some(answered);
        }
        if self.expanded.is_none() {
            let first = self.options.iter().find(|o| {
                (self.value.contains(&o.id) || (self.value.is_empty() && o.recommended)) && o.has_details()
            });
            self.expanded = Some(if self.multiple { None } else { first.map(|o| o.id.clone()) });
        }
        let open = self.is_open();
        let header = self.header(answered, open, window, cx);
        let body = open.then(|| {
            let choices = self.choices(window, cx);
            let can_reply = self.on_reply.is_some() && !answered;
            let reply = can_reply.then(|| {
                let field = self.reply_field(window, cx);
                let disabled = self.disabled;
                field.update(cx, |field, cx| field.set_disabled(disabled, cx));
                field
            });
            let ready = self.ready();
            let narrow = self.narrow;
            let send = Button::new((self.eid(), "send"), self.send_label())
                .variant(ButtonVariant::Primary)
                .size(if narrow { Size::Lg } else { Size::Sm })
                .when(narrow, |b| b.px(sp(16.)))
                .loading(status == QuestionStatus::Sending)
                .disabled(self.disabled || !ready)
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)));
            let status_line = self.status_line();
            let shown = self.shown_thread();
            let theme = cx.theme();
            let c = &theme.color;
            let t = &theme.text;
            div()
                .flex()
                .flex_col()
                .gap(sp(12.))
                .child(choices)
                .when(!answered, |this| {
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(sp(8.))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .text_size(px(t.xs.size))
                                    .line_height(px(t.xs.line_height))
                                    .text_color(c.fg_subtle)
                                    .child(web_text(SharedString::from(status_line))),
                            )
                            .child(send),
                    )
                })
                .when(!shown.is_empty() || reply.is_some(), |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(sp(10.))
                            .pt(sp(12.))
                            .shadow(vec![hairline(Edge::Top, c.line)])
                            .child(Text::new("Conversation").size(TextSize::Xs).caps().tracking(0.12).color(c.fg_subtle))
                            .when(!shown.is_empty(), |this| this.child(thread_messages(&shown, theme)))
                            .children(reply),
                    )
                })
        });
        let theme = cx.theme();
        let c = &theme.color;
        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .gap(sp(12.))
            .rounded(px(theme.radius.card))
            .bg(c.surface)
            .shadow(elevation_with_ring(theme, 1, c.line_soft))
            .p(sp(if self.narrow { 14. } else { 16. })) // web: `p-4 @max-[32rem]:p-3.5`
            .font_family(theme.font.sans.clone())
            .text_color(c.fg)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(width_probe(cx.entity().downgrade(), |this: &mut Question, width| {
                let narrow = width < NARROW_BELOW;
                std::mem::replace(&mut this.narrow, narrow) != narrow
            }))
            .child(header)
            .children(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn details_follow_the_web() {
        assert!(!QuestionOption::new("a", "A").has_details());
        assert!(QuestionOption::new("a", "A").effort(Effort::Low).has_details());
        assert!(QuestionOption::new("a", "A").detail("x").has_details());
    }
}
