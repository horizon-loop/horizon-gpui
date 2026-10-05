//! `ChatMessage` (web `ai/ChatMessage.tsx`): one chat turn: a user bubble, an assistant block (avatar, thinking, tool
//! calls, streamed answer, error, actions), a centred system pill or a tool turn.
//!
//! A message is drawn as a sequence of **parts** ([`Part`]: the header, the thought trace, the tool calls, one part
//! per markdown block, the error, the actions). [`ChatMessage`] stacks them in a column; [`crate::ChatThread`] gives
//! each part its own `list()` row, so a long answer never becomes one tall row and a streaming answer re-lays out
//! only its last block. Both paint the same parts with the same spacing.
//!
//! Web: user `flex flex-col items-end gap-1.5`, bubble `max-w-[85%] rounded-hz-card rounded-br-hz-chip bg-hz-hover-2
//! px-3.5 py-2.5 text-hz-md`, time `text-hz-xs text-hz-fg-subtle`; system pill `rounded-full bg-hz-hover-2 px-3 py-1
//! text-hz-sm text-hz-fg-muted`; assistant `flex gap-3`: 24px bot avatar (`mt-0.5`), column `gap-2 text-hz-md`:
//! header `h-6 gap-2 text-hz-base` (name medium, model mono xs muted, time xs subtle), ThoughtTrace, tool calls,
//! StreamedAnswer, danger InlineAlert "<name> could not finish" with a Retry button, then the actions (`sm`
//! IconButtons Copy / Retry / Good / Bad response) at `opacity-0` until the message is hovered.

use crate::chips::AttachmentChip;
use crate::markdown::{BLOCK_GAP, BlockOptions, BlockTail, block_element};
use crate::thought_trace::ThoughtTrace;
use crate::tool_calls::{has_tool_calls_renderer, render_tool_calls};
use crate::types::{ChatMessageData, ChatRole};
use crate::chips::Caret;
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::*, px, relative,
};
use horizon_core::components::{Button, IconButton, IconName};
use horizon_core::{ActiveTheme, Size, Tone};
use horizon_data::{Avatar, AvatarSize};
use horizon_feedback::InlineAlert;
use horizon_text::{Block, MarkdownDoc};
use std::rc::Rc;
use std::sync::Arc;

/// A reader's rating of an answer (web `onFeedback("up" | "down")`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feedback {
    Up,
    Down,
}

pub(crate) type CopyText = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
pub(crate) type Retry = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub(crate) type OnFeedback = Rc<dyn Fn(Feedback, &mut Window, &mut App) + 'static>;

/// Assistant column indent: 24px avatar + `gap-3`.
pub(crate) const INDENT: f32 = 36.;
/// Gap between the parts of an assistant message (web `gap-2`).
pub(crate) const PART_GAP: f32 = 8.;

/// One piece of a message, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Part {
    /// A user turn (attachments, bubble, time).
    User,
    /// A system pill.
    System,
    /// A tool turn (tool calls and raw output).
    Tool,
    /// Assistant: avatar, name, model, time.
    Header,
    Thinking,
    ToolCalls,
    /// Assistant streaming with no text yet: the idle caret.
    Waiting,
    /// Assistant answer block `n` of the markdown doc.
    Block(u32),
    Error,
    Actions,
    /// A host view under the message ([`crate::ChatThread::message_extra`]); only ChatThread adds it.
    Extra,
}

/// The parts of `msg` whose answer parsed into `blocks` blocks.
pub(crate) fn parts_for(msg: &ChatMessageData, blocks: usize, cx: &App) -> Vec<Part> {
    match msg.role {
        ChatRole::User => vec![Part::User],
        ChatRole::System => vec![Part::System],
        ChatRole::Tool => vec![Part::Tool],
        ChatRole::Assistant => {
            let mut parts = vec![Part::Header];
            if msg.thinking.is_some() {
                parts.push(Part::Thinking);
            }
            if !msg.tool_calls.is_empty() && has_tool_calls_renderer(cx) {
                parts.push(Part::ToolCalls);
            }
            let has_content = msg.content.as_ref().is_some_and(|c| !c.is_empty());
            if has_content && blocks > 0 {
                parts.extend((0..blocks as u32).map(Part::Block));
            } else if msg.streaming {
                parts.push(Part::Waiting);
            }
            if msg.error.is_some() {
                parts.push(Part::Error);
            }
            if !msg.streaming && has_content && msg.error.is_none() {
                parts.push(Part::Actions);
            }
            parts
        }
    }
}

/// The markdown of an assistant message: cached when finished, parsed in streaming mode while it arrives.
pub(crate) fn message_doc(msg: &ChatMessageData, cx: &mut App) -> Option<Arc<MarkdownDoc>> {
    if msg.role != ChatRole::Assistant {
        return None;
    }
    let content = msg.content.as_ref().filter(|c| !c.is_empty())?;
    Some(if msg.streaming { Arc::new(MarkdownDoc::streaming(content)) } else { horizon_text::markdown(content, cx) })
}

/// How the actions part shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionsShow {
    /// Visible while the element group `GROUP` is hovered (standalone message).
    OnGroupHover,
    Shown,
    Hidden,
}

pub(crate) const GROUP: &str = "hz-chat-message";

/// Everything a part needs from its message and its host.
pub(crate) struct PartCtx<'a> {
    pub msg: &'a ChatMessageData,
    pub blocks: &'a [Block],
    pub assistant_name: SharedString,
    pub on_copy: Option<CopyText>,
    pub on_retry: Option<Retry>,
    /// Records the choice (host state) and reports it.
    pub on_feedback: OnFeedback,
    pub feedback: Option<Feedback>,
    pub actions: ActionsShow,
    /// Live parts animate (trace spinner, running tools, idle caret); false = their resting frame, no frames.
    pub animated: bool,
}

fn part_id(msg: &ChatMessageData, name: impl Into<SharedString>) -> ElementId {
    ElementId::NamedChild(Arc::new(ElementId::Name(msg.id.clone())), name.into())
}

/// One part with its top spacing inside the message (the first part has none).
pub(crate) fn part_element(ctx: &PartCtx, part: Part, window: &mut Window, cx: &mut App) -> AnyElement {
    let msg = ctx.msg;
    let indent = |el: AnyElement, gap: f32| div().pl(px(INDENT)).pt(px(gap)).child(el).into_any_element();
    match part {
        Part::User => user_turn(msg, cx).into_any_element(),
        Part::System => system_pill(msg, cx).into_any_element(),
        Part::Tool => tool_turn(msg, ctx.animated, window, cx),
        Part::Header => header(ctx, cx).into_any_element(),
        Part::Thinking => match &msg.thinking {
            Some(data) => indent(ThoughtTrace::new(part_id(msg, "thinking"), data.clone()).animated(ctx.animated).into_any_element(), PART_GAP),
            None => div().into_any_element(),
        },
        Part::ToolCalls => match render_tool_calls(part_id(msg, "tools"), &msg.tool_calls, ctx.animated, window, cx) {
            Some(el) => indent(el, PART_GAP),
            None => div().into_any_element(),
        },
        Part::Waiting => {
            let md = cx.theme().text.md;
            let caret = div().h(px(md.line_height)).pl(px(2.)).pt(px(3.)).child(Caret::new(part_id(msg, "caret")).idle(ctx.animated));
            indent(caret.into_any_element(), PART_GAP)
        }
        Part::Block(n) => {
            let Some(block) = ctx.blocks.get(n as usize) else { return div().into_any_element() };
            let last = n as usize + 1 == ctx.blocks.len();
            let tail = if last && msg.streaming { BlockTail { fade: true, caret: true } } else { BlockTail::default() };
            let options = BlockOptions {
                on_copy_code: ctx.on_copy.clone().map(|f| -> crate::markdown::CopyCode { f }),
                streaming: msg.streaming,
            };
            let md = cx.theme().text.md;
            let fg = cx.theme().color.fg;
            let el = block_element(part_id(msg, format!("b{}", block.id.0)), block, &tail, &options, window, cx);
            let body = div().text_size(px(md.size)).line_height(px(md.line_height)).text_color(fg).child(el);
            indent(body.into_any_element(), if n == 0 { PART_GAP } else { BLOCK_GAP })
        }
        Part::Error => indent(error_alert(ctx, cx), PART_GAP),
        Part::Actions => indent(actions(ctx, cx), PART_GAP),
        // ChatThread renders its extra views itself; a standalone message has none.
        Part::Extra => div().into_any_element(),
    }
}

fn header(ctx: &PartCtx, cx: &App) -> Div {
    let msg = ctx.msg;
    let theme = cx.theme();
    let c = &theme.color;
    let (xs, base) = (theme.text.xs, theme.text.base);
    div()
        .relative()
        .h(px(24.))
        .pl(px(INDENT))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(base.size))
        .line_height(px(base.line_height))
        .text_color(c.fg)
        // `mt-0.5` avatar, absolute so the header keeps the web's 24px (the avatar column is separate there).
        .child(div().absolute().left_0().top(px(2.)).child(Avatar::new(ctx.assistant_name.clone()).bot(true).size(AvatarSize::S24)))
        .child(div().font_weight(FontWeight::MEDIUM).child(ctx.assistant_name.clone()))
        .when_some(msg.model.clone(), |this, model| {
            this.child(
                div()
                    .font_family(theme.font.mono.clone())
                    .text_size(px(xs.size))
                    .line_height(px(xs.line_height))
                    .text_color(c.fg_muted)
                    .child(model),
            )
        })
        .when_some(msg.created_at.clone(), |this, at| {
            this.child(div().text_size(px(xs.size)).line_height(px(xs.line_height)).text_color(c.fg_subtle).child(at))
        })
}

fn user_turn(msg: &ChatMessageData, cx: &App) -> Div {
    let theme = cx.theme();
    let c = &theme.color;
    let (md, xs) = (theme.text.md, theme.text.xs);
    let (card, chip) = (theme.radius.card, theme.radius.chip);
    let content = msg.content.clone().filter(|t| !t.is_empty());
    div()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(6.))
        .when(!msg.attachments.is_empty(), |this| {
            this.child(
                div()
                    .max_w(relative(0.85))
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(6.))
                    .children(msg.attachments.iter().cloned().map(AttachmentChip::new)),
            )
        })
        .when_some(content, |this, content| {
            this.child(
                div()
                    .max_w(relative(0.85))
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(px(card))
                    .rounded_br(px(chip))
                    .bg(c.hover_2)
                    .text_size(px(md.size))
                    .line_height(px(md.line_height))
                    .text_color(c.fg)
                    .child(content),
            )
        })
        .when_some(msg.created_at.clone(), |this, at| {
            this.child(div().text_size(px(xs.size)).line_height(px(xs.line_height)).text_color(c.fg_subtle).child(at))
        })
}

fn system_pill(msg: &ChatMessageData, cx: &App) -> Div {
    let theme = cx.theme();
    let c = &theme.color;
    let sm = theme.text.sm;
    div().flex().justify_center().child(
        div()
            .rounded_full()
            .bg(c.hover_2)
            .px(px(12.))
            .py(px(4.))
            .text_size(px(sm.size))
            .line_height(px(sm.line_height))
            .text_color(c.fg_muted)
            .child(msg.content.clone().unwrap_or_default()),
    )
}

fn tool_turn(msg: &ChatMessageData, animated: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let calls = render_tool_calls(part_id(msg, "tools"), &msg.tool_calls, animated, window, cx);
    let theme = cx.theme();
    let c = &theme.color;
    let sm = theme.text.sm;
    let output = msg.content.clone().filter(|t| !t.is_empty()).map(|content| {
        div()
            .id(part_id(msg, "output"))
            .max_h(px(160.))
            .overflow_y_scroll()
            .rounded(px(theme.radius.key))
            .bg(c.inset)
            .px(px(12.))
            .py(px(8.))
            .font_family(theme.font.mono.clone())
            .text_size(px(sm.size))
            .line_height(px(sm.line_height))
            .text_color(c.fg_muted)
            .child(content)
    });
    div().flex().flex_col().gap(px(6.)).pl(px(INDENT)).children(calls).children(output).into_any_element()
}

fn error_alert(ctx: &PartCtx, cx: &App) -> AnyElement {
    let msg = ctx.msg;
    let base = cx.theme().text.base;
    // Web: `flex flex-wrap items-center gap-2`. Taffy wraps a text item at its min-content inside the alert's
    // shrink-to-fit column, which put Retry on its own line at every width; a no-wrap row whose text shrinks keeps
    // them on one line (the text wraps inside itself when narrow).
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().min_w_0().flex_shrink(1.).line_height(px(base.line_height)).child(msg.error.clone().unwrap_or_default()));
    if let Some(on_retry) = ctx.on_retry.clone() {
        row = row.child(
            Button::new(part_id(msg, "retry"), "Retry")
                .size(Size::Sm)
                .flex_none()
                .leading(IconName::Refresh)
                .on_click(move |_, window, cx| on_retry(window, cx)),
        );
    }
    InlineAlert::new()
        .tone(Tone::Danger)
        .title(format!("{} could not finish", ctx.assistant_name))
        .icon(IconName::Error)
        .child(row)
        .into_any_element()
}

fn actions(ctx: &PartCtx, _cx: &App) -> AnyElement {
    let msg = ctx.msg;
    let content = msg.content.clone().unwrap_or_default();
    let copy = {
        let on_copy = ctx.on_copy.clone();
        IconButton::new(part_id(msg, "copy"), IconName::Copy).size(Size::Sm).label("Copy").on_click(move |_, window, cx| {
            if let Some(on_copy) = &on_copy {
                on_copy(&content, window, cx);
            }
        })
    };
    let retry = ctx.on_retry.clone().map(|on_retry| {
        IconButton::new(part_id(msg, "retry-action"), IconName::Refresh)
            .size(Size::Sm)
            .label("Retry")
            .on_click(move |_, window, cx| on_retry(window, cx))
    });
    let rate = |choice: Feedback, icon: IconName, label: &'static str, name: &'static str| {
        let on_feedback = ctx.on_feedback.clone();
        IconButton::new(part_id(msg, name), icon)
            .size(Size::Sm)
            .label(label)
            .selected(ctx.feedback == Some(choice))
            .on_click(move |_, window, cx| on_feedback(choice, window, cx))
    };
    // Web `-ml-1`: negative margins on a shrink-wrapped row collapse in GPUI, so the row shifts left as a whole.
    let row = div()
        .relative()
        .left(px(-4.))
        .flex()
        .items_center()
        .gap(px(2.))
        .child(copy)
        .children(retry)
        .child(rate(Feedback::Up, IconName::ThumbsUp, "Good response", "up"))
        .child(rate(Feedback::Down, IconName::ThumbsDown, "Bad response", "down"));
    match ctx.actions {
        ActionsShow::Shown => row.into_any_element(),
        ActionsShow::Hidden => row.opacity(0.).into_any_element(),
        ActionsShow::OnGroupHover => row.opacity(0.).group_hover(GROUP, |s| s.opacity(1.)).into_any_element(),
    }
}

#[derive(IntoElement)]
pub struct ChatMessage {
    message: ChatMessageData,
    assistant_name: SharedString,
    on_copy: Option<CopyText>,
    on_retry: Option<Retry>,
    on_feedback: Option<OnFeedback>,
    animated: bool,
    style: StyleRefinement,
}

impl ChatMessage {
    pub fn new(message: ChatMessageData) -> Self {
        ChatMessage {
            message,
            assistant_name: "Apollo".into(),
            on_copy: None,
            on_retry: None,
            on_feedback: None,
            animated: true,
            style: StyleRefinement::default(),
        }
    }

    /// The assistant's display name. Default "Apollo".
    pub fn assistant_name(mut self, name: impl Into<SharedString>) -> Self {
        self.assistant_name = name.into();
        self
    }

    /// Live parts animate (default). `false` renders their resting frame and requests no frames (galleries at rest).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Copy (the answer's text, or a code block's code).
    pub fn on_copy(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(handler));
        self
    }

    /// Shows Retry (in the error alert and the actions).
    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    pub fn on_feedback(mut self, handler: impl Fn(Feedback, &mut Window, &mut App) + 'static) -> Self {
        self.on_feedback = Some(Rc::new(handler));
        self
    }
}

impl Styled for ChatMessage {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ChatMessage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ChatMessage { message, assistant_name, on_copy, on_retry, on_feedback, animated, style } = self;
        let doc = message_doc(&message, cx);
        let blocks: &[Block] = doc.as_deref().map_or(&[], |d| d.blocks());
        let parts = parts_for(&message, blocks.len(), cx);
        let chosen = window.use_keyed_state(part_id(&message, "feedback"), cx, |_, _| None::<Feedback>);
        let feedback = *chosen.read(cx);
        let record: OnFeedback = Rc::new(move |choice, window, cx| {
            chosen.update(cx, |state, cx| {
                *state = Some(choice);
                cx.notify();
            });
            if let Some(on_feedback) = &on_feedback {
                on_feedback(choice, window, cx);
            }
        });
        let ctx = PartCtx {
            msg: &message,
            blocks,
            assistant_name,
            on_copy,
            on_retry,
            on_feedback: record,
            feedback,
            actions: ActionsShow::OnGroupHover,
            animated,
        };
        let children: Vec<AnyElement> = parts.iter().map(|&part| part_element(&ctx, part, window, cx)).collect();
        let mut root = div().group(GROUP).flex().flex_col().min_w_0().children(children);
        root.style().refine(&style);
        root
    }
}
