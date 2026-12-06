//! The conversation under a [`crate::Question`] or a [`crate::ReviewFinding`] (web `ai/thread.tsx`): replies with
//! small avatars, names and `inline code`, and the one-line [`ReplyField`].
//!
//! Look: row gap 10; avatar 20 round, `hover-2` fill, initial 10/600 `fg-muted` (agent: the AI gradient with a 12
//! sparkle in `fg-on-accent`); name 12/600 `fg`, meta 11 `fg-subtle` (gap 8, on the baseline); text 12/16 `fg`, 1 px
//! below. Inline code: mono on a `hover-2` chip (`plain`: mono only, footnotes). The reply field is a field well
//! (`px-2.5 text-hz-base`) with a trailing 24 round send button (14 icon, `fg-subtle`).
//!
//! Inline code chips: GPUI text runs carry a background but no font size, padding or radius, so the code and its
//! chip's 4 px sides come from `horizon_chat::inline_code`: 12 px mono, a 4 px pad on the chip fill each side.

use horizon_core::sp;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Font, FontWeight,
    HighlightStyle, Hsla, IntoElement, KeyDownEvent, ParentElement, Render, SharedString, Styled, StyledText,
    Subscription, TextRun, Window, div, font, prelude::*, px,
};
use horizon_chat::inline_code;
use horizon_core::color::mix;
use horizon_core::components::text::web_text;
use horizon_core::components::{Icon, IconName};
use horizon_core::infra::field::{TextField, TextFieldEvent};
use horizon_core::{ActiveTheme, Theme};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

/// One message in a Question's or ReviewFinding's thread (web `ThreadReply`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThreadReply {
    pub id: Option<SharedString>,
    /// Display name ("You", "Dana", "Reviewer"); its first letter is the avatar.
    pub author: SharedString,
    pub text: SharedString,
    /// Muted note after the name: a role ("author") or a revision ("rev 2").
    pub meta: Option<SharedString>,
    /// Written by the agent: the avatar is the AI gradient with a sparkle.
    pub agent: bool,
}

impl ThreadReply {
    pub fn new(author: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        ThreadReply { author: author.into(), text: text.into(), ..Default::default() }
    }

    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    pub fn agent(mut self, agent: bool) -> Self {
        self.agent = agent;
        self
    }
}

/// Splits `text` at `` `code` `` spans (web `/(`[^`]+`)/`): (text, is code) pieces in order.
pub(crate) fn code_spans(text: &str) -> Vec<(&str, bool)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        match after.find('`') {
            Some(end) if end > 0 => {
                if start > 0 {
                    out.push((&rest[..start], false));
                }
                out.push((&after[..end], true));
                rest = &after[end + 1..];
            }
            _ => {
                out.push((&rest[..=start], false));
                rest = after;
            }
        }
    }
    if !rest.is_empty() {
        out.push((rest, false));
    }
    out
}

/// Web `InlineText`: `text` with its `` `code` `` spans in mono, on a `hover-2` chip at `text-hz-sm` with `px-1`
/// unless `plain`. The font size (`prose`, which picks the code font) and line height come from the enclosing element;
/// a chip in 13 or 14px prose needs `horizon_chat::register_inline_fonts`.
pub fn inline_text(text: &str, plain: bool, prose: f32, color: Hsla, theme: &Theme) -> StyledText {
    let sans = font(theme.font.sans.clone());
    let code = (!plain).then(|| inline_code(prose));
    let scaled = code.as_ref().and_then(|code| code.family.clone());
    let mono = font(scaled.clone().unwrap_or_else(|| theme.font.mono.clone()));
    // A pad in the scaled family is its own glyph; otherwise it is a space of the prose font.
    let pad_font = if scaled.is_some() { &mono } else { &sans };
    let chip = (!plain).then_some(theme.color.hover_2);
    let run = |len: usize, font: &Font, background: Option<Hsla>| TextRun {
        len,
        font: font.clone(),
        color,
        background_color: background,
        underline: None,
        strikethrough: None,
    };
    let mut out = String::with_capacity(text.len() + 8);
    let mut runs = Vec::new();
    for (piece, is_code) in code_spans(text) {
        if !is_code {
            out.push_str(piece);
            runs.push(run(piece.len(), &sans, None));
            continue;
        }
        if let Some(code) = &code {
            out.push_str(code.pad);
            runs.push(run(code.pad.len(), pad_font, chip));
        }
        out.push_str(piece);
        runs.push(run(piece.len(), &mono, chip));
        if let Some(code) = &code {
            out.push_str(code.pad);
            runs.push(run(code.pad.len(), pad_font, chip));
        }
    }
    if out.is_empty() {
        out.push(' ');
        runs.push(run(1, &sans, None));
    }
    StyledText::new(out).with_runs(runs)
}

/// Web `text-hz-ai`: the AI text gradient (`ai-text-1`, `ai-text-2` 55%, `ai-text-3` at 110°) clipped to the glyphs;
/// one colour per character, sampled at its centre across the shaped line.
pub(crate) fn ai_text(text: SharedString, size: f32, weight: FontWeight, window: &mut Window, cx: &App) -> StyledText {
    let mut style = window.text_style();
    style.font_family = cx.theme().font.sans.clone();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    let line = window.text_system().shape_line(text.clone(), px(size), &[run], None);
    let width = f32::from(line.width).max(1.);
    let o = &cx.theme().oklch;
    let (a, b, c) = (o.ai_text_1, o.ai_text_2, o.ai_text_3);
    let highlights: Vec<(Range<usize>, HighlightStyle)> = text
        .char_indices()
        .map(|(start, ch)| {
            let end = start + ch.len_utf8();
            let f = ((f32::from(line.x_for_index(start)) + f32::from(line.x_for_index(end))) / 2. / width).clamp(0., 1.);
            let color = if f < 0.55 { mix(a, b, f / 0.55) } else { mix(b, c, (f - 0.55) / 0.45) };
            (start..end, HighlightStyle { color: Some(color.into()), ..Default::default() })
        })
        .collect();
    StyledText::new(text).with_highlights(highlights)
}

/// The 20 px avatar: the author's initial on `hover-2`, or the AI gradient with a sparkle.
fn avatar(reply: &ThreadReply, theme: &Theme) -> AnyElement {
    let c = &theme.color;
    let base = div().relative().size(sp(20.)).flex_none().flex().items_center().justify_center().rounded_full();
    if reply.agent {
        let fill = match theme.depth.ai.face.split_halves() {
            Some((split, left, right)) => base
                .child(div().absolute().top_0().bottom_0().left_0().w(gpui::relative(split)).rounded_l(px(10.)).bg(left))
                .child(div().absolute().top_0().bottom_0().right_0().w(gpui::relative(1. - split)).rounded_r(px(10.)).bg(right)),
            None => base.bg(c.ai_2),
        };
        return fill.child(Icon::new(IconName::Sparkles).size(sp(12.)).color(c.fg_on_accent)).into_any_element();
    }
    let initial: String = reply.author.trim().chars().next().map(|ch| ch.to_uppercase().collect()).unwrap_or_default();
    base.bg(c.hover_2)
        .text_size(px(10.))
        .line_height(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c.fg_muted)
        .child(web_text(SharedString::from(initial)))
        .into_any_element()
}

/// Web `ThreadMessages`: the replies, oldest first.
pub fn thread_messages(replies: &[ThreadReply], theme: &Theme) -> gpui::Div {
    let c = &theme.color;
    let t = &theme.text;
    div().flex().flex_col().gap(sp(10.)).children(replies.iter().map(|reply| {
        div()
            .flex()
            .gap(sp(10.))
            .child(avatar(reply, theme))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(sp(8.))
                            .child(
                                div()
                                    .text_size(px(t.sm.size))
                                    .line_height(px(t.sm.line_height))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.fg)
                                    .child(web_text(reply.author.clone())),
                            )
                            .when_some(reply.meta.clone(), |this, meta| {
                                this.child(
                                    div()
                                        .text_size(px(t.xs.size))
                                        .line_height(px(t.xs.line_height))
                                        .text_color(c.fg_subtle)
                                        .child(web_text(meta)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .mt(sp(1.)) // optical: web `mt-px`
                            .text_size(px(t.sm.size))
                            .line_height(px(t.sm.line_height))
                            .text_color(c.fg)
                            .child(web_text(inline_text(&reply.text, false, t.sm.size, c.fg, theme))),
                    ),
            )
    }))
}

/// What a [`ReplyField`] reports.
#[derive(Clone, Debug, PartialEq)]
pub enum ReplyFieldEvent {
    /// Enter or the send button, with the trimmed text (the field is cleared).
    Send(SharedString),
    /// Escape (only when [`ReplyField::cancellable`]).
    Cancel,
}

/// Web `ReplyField`: a one-line reply well; Enter sends and clears, Escape cancels when cancellable.
pub struct ReplyField {
    field: Entity<TextField>,
    has_text: Rc<Cell<bool>>,
    cancellable: bool,
    _subscription: Subscription,
}

impl EventEmitter<ReplyFieldEvent> for ReplyField {}

impl ReplyField {
    pub fn new(
        id: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id: SharedString = id.into();
        let has_text = Rc::new(Cell::new(false));
        let this = cx.entity().downgrade();
        let shown = has_text.clone();
        let send_id = SharedString::from(format!("{id}-send"));
        let field = cx.new(|cx| {
            TextField::new(id.clone(), window, cx)
                .placeholder(placeholder)
                // web: `px-2.5 text-hz-base`
                .px(sp(10.))
                .text_size(px(13.))
                .trailing(move |_, cx| {
                    let theme = cx.theme();
                    let (subtle, hover, fg) = (theme.color.fg_subtle, theme.color.hover, theme.color.fg);
                    let enabled = shown.get();
                    let this = this.clone();
                    div()
                        .id(send_id.clone())
                        .mr(sp(-4.)) // optical: web `-mr-1`, the round button sits into the well's padding
                        .size(sp(24.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .text_color(subtle)
                        .when(enabled, |this| this.cursor_pointer().hover(move |s| s.bg(hover).text_color(fg)))
                        .on_click(move |_, window, cx| {
                            this.update(cx, |reply, cx| reply.send(window, cx)).ok();
                        })
                        .child(Icon::new(IconName::Send).size(sp(14.)))
                })
        });
        let flag = has_text.clone();
        let subscription = cx.subscribe_in(&field, window, move |reply, _, event: &TextFieldEvent, window, cx| match event {
            TextFieldEvent::Change(text) => flag.set(!text.trim().is_empty()),
            TextFieldEvent::Submit(_) => reply.send(window, cx),
            TextFieldEvent::Clear => flag.set(false),
        });
        ReplyField { field, has_text, cancellable: false, _subscription: subscription }
    }

    /// Escape reports [`ReplyFieldEvent::Cancel`] (ReviewFinding closes its field).
    pub fn cancellable(mut self, cancellable: bool) -> Self {
        self.cancellable = cancellable;
        self
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_disabled(disabled, cx));
    }

    pub fn value(&self, cx: &App) -> SharedString {
        self.field.read(cx).value()
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.field.update(cx, |field, cx| field.focus(window, cx));
    }

    /// Sends the trimmed text (nothing when empty) and clears the field.
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value();
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let text = SharedString::from(text.to_owned());
        self.field.update(cx, |field, cx| field.set_value("", window, cx));
        self.has_text.set(false);
        cx.emit(ReplyFieldEvent::Send(text));
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.cancellable && event.keystroke.key == "escape" {
            cx.stop_propagation();
            cx.emit(ReplyFieldEvent::Cancel);
        }
    }
}

impl Focusable for ReplyField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Render for ReplyField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().on_key_down(cx.listener(Self::on_key)).child(self.field.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::code_spans;

    #[test]
    fn code_spans_split_like_the_web() {
        assert_eq!(code_spans("retries `gateway.post` after"), vec![("retries ", false), ("gateway.post", true), (" after", false)]);
        assert_eq!(code_spans("a `` b"), vec![("a `", false), ("`", false), (" b", false)]);
        assert_eq!(code_spans("``x`"), vec![("`", false), ("x", true)]);
        assert_eq!(code_spans("`x`"), vec![("x", true)]);
        assert_eq!(code_spans("lone ` tick"), vec![("lone `", false), (" tick", false)]);
    }
}
