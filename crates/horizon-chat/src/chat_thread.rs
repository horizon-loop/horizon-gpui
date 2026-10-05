//! `ChatThread` (web `ai/ChatThread.tsx`): a scrolling conversation in a centred column that sticks to the bottom as
//! content arrives, with a "Jump to latest" button while the reader is scrolled away, a default empty state with
//! suggested prompts and an optional "thinking" placeholder.
//!
//! Host extras (no web counterpart): [`ChatThread::message_extra`] puts a host view (a comment card, a preview) under
//! a message as one extra row. The view is the host's entity, so it updates by notifying itself: no message diff, no
//! row splice. Its height is re-measured while visible; [`ChatThread::remeasure_extra`] covers a change off screen.
//!
//! Performance (the 500-message case): the thread is one `list()` whose rows are message **parts**
//! ([`crate::chat_message`]): a header, a trace, one row per markdown block, ... So only rows near the viewport are
//! built, no row is taller than a block, and an update splices only the rows that changed: the thread diffs each
//! changed message's parts (by part and block fingerprint) and calls `ListState::splice` for the changed middle,
//! so measured heights of everything else stay valid. A streaming message keeps an incremental `MarkdownDoc`:
//! [`ChatThread::append`] re-parses only the tail and re-lays out only its last block.
//!
//! Web: root `relative flex min-h-0 flex-1 flex-col bg-hz-surface`; viewport `hz-scrollbar overflow-y-auto`; content
//! `mx-auto w-full max-w-3xl px-4 py-6 gap-6`; jump button `sm` with ArrowDown, `absolute inset-x-0 bottom-3`
//! centred. Follow-the-tail is GPUI's `FollowMode::Tail` (stops when the reader scrolls up, resumes at the bottom).

use crate::chat_message::{
    ActionsShow, CopyText, Feedback, INDENT, OnFeedback, PART_GAP, Part, PartCtx, Retry, part_element, parts_for,
};
use crate::types::{ChatMessageData, ChatRole, ThoughtStatus, ThoughtStep, ThoughtTraceData};
use gpui::{
    AnyElement, AnyView, App, Context, ElementId, FollowMode, FontWeight, IntoElement, ListAlignment, ListState,
    ParentElement, Render, SharedString, Styled, Window, div, list, prelude::*, px, relative,
};
use horizon_core::components::{Button, Icon, IconName, ScrollArea};
use horizon_core::{ActiveTheme, Size};
use horizon_text::MarkdownDoc;
use std::rc::Rc;
use std::sync::Arc;

type ElementBuilder = Box<dyn Fn(&mut Window, &mut App) -> AnyElement + 'static>;
type Suggestion = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
type RetryId = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
type FeedbackId = Rc<dyn Fn(&SharedString, Feedback, &mut Window, &mut App) + 'static>;
type Extra = Rc<dyn Fn(&ChatMessageData, &mut App) -> Option<AnyView> + 'static>;

/// Content column (web `max-w-3xl`).
const MAX_W: f32 = 768.;
/// Gap between messages (web `gap-6`).
const MESSAGE_GAP: f32 = 24.;
const TYPING_ID: &str = "typing";

/// A message's markdown: from the content cache when finished, owned and appended to while streaming.
enum Doc {
    None,
    Cached(Arc<MarkdownDoc>),
    Live(Box<MarkdownDoc>),
}

impl Doc {
    fn blocks(&self) -> &[horizon_text::Block] {
        match self {
            Doc::None => &[],
            Doc::Cached(doc) => doc.blocks(),
            Doc::Live(doc) => doc.blocks(),
        }
    }

    fn for_message(msg: &ChatMessageData, cx: &mut App) -> Doc {
        if msg.role != ChatRole::Assistant {
            return Doc::None;
        }
        match msg.content.as_ref().filter(|c| !c.is_empty()) {
            None if msg.streaming => Doc::Live(Box::new(MarkdownDoc::streaming(""))),
            None => Doc::None,
            Some(content) if msg.streaming => Doc::Live(Box::new(MarkdownDoc::streaming(content))),
            Some(content) => Doc::Cached(horizon_text::markdown(content, cx)),
        }
    }
}

struct Entry {
    msg: ChatMessageData,
    doc: Doc,
    /// The parts shown, and per part a fingerprint (block content hash, the extra view's entity id, else 0) for the
    /// row diff.
    parts: Vec<(Part, u64)>,
    feedback: Option<Feedback>,
    /// The host's view under the message ([`ChatThread::message_extra`]).
    extra: Option<AnyView>,
}

impl Entry {
    fn new(msg: ChatMessageData, extra: Option<AnyView>, cx: &mut App) -> Entry {
        let doc = Doc::for_message(&msg, cx);
        let mut entry = Entry { msg, doc, parts: Vec::new(), feedback: None, extra };
        entry.parts = entry.compute_parts(cx);
        entry
    }

    fn compute_parts(&self, cx: &App) -> Vec<(Part, u64)> {
        let blocks = self.doc.blocks();
        let mut parts: Vec<(Part, u64)> = parts_for(&self.msg, blocks.len(), cx)
            .into_iter()
            .map(|part| {
                let fp = match part {
                    Part::Block(n) => blocks.get(n as usize).map_or(0, |b| b.fingerprint),
                    _ => 0,
                };
                (part, fp)
            })
            .collect();
        if let Some(extra) = &self.extra {
            parts.push((Part::Extra, extra.entity_id().as_u64()));
        }
        parts
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    Empty,
    Part { entry: usize, part: usize },
    Footer,
}

pub struct ChatThread {
    id: SharedString,
    entries: Vec<Entry>,
    rows: Vec<Row>,
    list: ListState,
    typing: bool,
    auto_scroll: bool,
    suggestions: Vec<SharedString>,
    assistant_name: SharedString,
    empty_state: Option<ElementBuilder>,
    footer: Option<ElementBuilder>,
    on_suggestion: Option<Suggestion>,
    on_copy: Option<CopyText>,
    on_retry: Option<RetryId>,
    on_feedback: Option<FeedbackId>,
    /// The message under the pointer (its actions show).
    /// The row under the pointer (message id, part): its message shows its actions.
    hovered: Option<(SharedString, usize)>,
    animated: bool,
    extra: Option<Extra>,
}

impl ChatThread {
    /// `id` must be unique in the window. Starts empty; add messages with [`ChatThread::messages`] /
    /// [`ChatThread::set_messages`].
    pub fn new(id: impl Into<SharedString>, _cx: &mut Context<Self>) -> Self {
        let list = ListState::new(0, ListAlignment::Top, px(600.));
        list.set_follow_mode(FollowMode::Tail);
        let mut this = ChatThread {
            id: id.into(),
            entries: Vec::new(),
            rows: Vec::new(),
            list,
            typing: false,
            auto_scroll: true,
            suggestions: Vec::new(),
            assistant_name: "Apollo".into(),
            empty_state: None,
            footer: None,
            on_suggestion: None,
            on_copy: None,
            on_retry: None,
            on_feedback: None,
            hovered: None,
            animated: true,
            extra: None,
        };
        this.rebuild_rows();
        this
    }

    /// Builder form of [`ChatThread::set_messages`].
    pub fn messages(mut self, messages: impl IntoIterator<Item = ChatMessageData>, cx: &mut Context<Self>) -> Self {
        self.set_messages(messages, cx);
        self
    }

    /// A host view under each message `extra` returns one for, as an extra row after the message's parts (a comment
    /// card under the message that sent it). Called when a message is added or changes (not for the typing
    /// placeholder); return the same view to keep it. The view updates by notifying itself; call
    /// [`ChatThread::remeasure_extra`] when its height may change while it is off screen.
    pub fn message_extra(
        mut self,
        extra: impl Fn(&ChatMessageData, &mut App) -> Option<AnyView> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let extra: Extra = Rc::new(extra);
        for entry in &mut self.entries {
            entry.extra = if entry.msg.id.as_ref() == TYPING_ID { None } else { extra(&entry.msg, cx) };
            entry.parts = entry.compute_parts(cx);
        }
        self.extra = Some(extra);
        self.rebuild_rows();
        self
    }

    /// Re-measures message `id`'s extra row (its view changed height while possibly off screen). Visible rows are
    /// measured every frame anyway.
    pub fn remeasure_extra(&mut self, id: &str) {
        let Some(ix) = self.entries.iter().position(|e| e.msg.id.as_ref() == id) else { return };
        let Some(part) = self.entries[ix].parts.iter().position(|(p, _)| *p == Part::Extra) else { return };
        let (start, _) = self.entry_rows(ix);
        self.list.remeasure_items(start + part..start + part + 1);
    }

    /// Shows an assistant "thinking" placeholder after the last message.
    pub fn typing(mut self, typing: bool, cx: &mut Context<Self>) -> Self {
        self.set_typing(typing, cx);
        self
    }

    /// Stay at the bottom while content arrives unless the reader scrolled up. Default true.
    pub fn auto_scroll(mut self, auto_scroll: bool) -> Self {
        self.auto_scroll = auto_scroll;
        self.list.set_follow_mode(if auto_scroll { FollowMode::Tail } else { FollowMode::Normal });
        if !auto_scroll {
            self.list.scroll_to(gpui::ListOffset { item_ix: 0, offset_in_item: px(0.) });
        }
        self
    }

    /// Live parts (thinking spinner, running tools, idle caret) animate. Default true; false = resting frames.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Suggested prompts in the default empty state.
    pub fn suggestions(mut self, suggestions: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.suggestions = suggestions.into_iter().map(Into::into).collect();
        self
    }

    /// The assistant's display name. Default "Apollo".
    pub fn assistant_name(mut self, name: impl Into<SharedString>) -> Self {
        self.assistant_name = name.into();
        self
    }

    /// Replaces the default empty state.
    pub fn empty_state<E: IntoElement>(mut self, render: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        self.empty_state = Some(Box::new(move |window, cx| render(window, cx).into_any_element()));
        self.rebuild_rows();
        self
    }

    /// Content after the messages, inside the scroll viewport (a pending permission prompt, a review button).
    pub fn footer<E: IntoElement>(mut self, render: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        self.footer = Some(Box::new(move |window, cx| render(window, cx).into_any_element()));
        self.rebuild_rows();
        self
    }

    pub fn on_suggestion(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_suggestion = Some(Rc::new(handler));
        self
    }

    pub fn on_copy(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(handler));
        self
    }

    /// Shows Retry on failed and finished answers; called with the message id.
    pub fn on_retry(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    pub fn on_feedback(mut self, handler: impl Fn(&SharedString, Feedback, &mut Window, &mut App) + 'static) -> Self {
        self.on_feedback = Some(Rc::new(handler));
        self
    }

    /// The list state (scroll position, follow mode) for hosts and tests.
    pub fn list_state(&self) -> &ListState {
        &self.list
    }

    /// Whether the end of the conversation is in view (the last row's bottom inside the viewport). Unlike
    /// `ListState::is_scrolled_to_end` this needs no measured heights for rows far away.
    pub fn is_at_bottom(&self) -> bool {
        let count = self.list.item_count();
        if count == 0 {
            return true;
        }
        let viewport = self.list.viewport_bounds();
        self.list.bounds_for_item(count - 1).is_some_and(|last| last.bottom() <= viewport.bottom() + px(1.))
    }

    /// The messages shown (without the typing placeholder).
    pub fn message_list(&self) -> impl Iterator<Item = &ChatMessageData> {
        self.entries.iter().filter(|e| e.msg.id.as_ref() != TYPING_ID || !self.typing).map(|e| &e.msg)
    }

    /// Replaces the conversation. Messages are matched by id: unchanged ones keep their rows (and measured heights),
    /// changed ones re-splice only their changed parts; a streaming message whose content extends the old one is
    /// appended to (tail re-parse only).
    pub fn set_messages(&mut self, messages: impl IntoIterator<Item = ChatMessageData>, cx: &mut Context<Self>) {
        let messages: Vec<ChatMessageData> = messages.into_iter().collect();
        let typing = self.typing;
        if typing {
            self.remove_typing();
        }
        let same_ids = messages.len() == self.entries.len()
            && messages.iter().zip(&self.entries).all(|(m, e)| m.id == e.msg.id);
        if same_ids {
            for (ix, msg) in messages.into_iter().enumerate() {
                if self.entries[ix].msg != msg {
                    self.update_entry(ix, msg, cx);
                }
            }
        } else if let Some(prefix) = self.common_prefix(&messages) {
            // Appended messages (the usual case): update the shared prefix, push the rest.
            let mut rest = messages.into_iter();
            for ix in 0..prefix {
                let msg = rest.next().expect("prefix");
                if self.entries[ix].msg != msg {
                    self.update_entry(ix, msg, cx);
                }
            }
            for msg in rest {
                self.push_entry(msg, cx);
            }
        } else {
            self.entries = messages
                .into_iter()
                .map(|m| {
                    let extra = self.extra.as_ref().and_then(|f| f(&m, cx));
                    Entry::new(m, extra, cx)
                })
                .collect();
            self.rebuild_rows();
        }
        if typing {
            self.add_typing(cx);
        }
        cx.notify();
    }

    /// Adds a message at the end.
    pub fn push(&mut self, message: ChatMessageData, cx: &mut Context<Self>) {
        let typing = self.typing;
        if typing {
            self.remove_typing();
        }
        self.push_entry(message, cx);
        if typing {
            self.add_typing(cx);
        }
        cx.notify();
    }

    /// Changes one message in place (`f` edits it); only its changed parts re-lay out.
    pub fn update(&mut self, id: &str, cx: &mut Context<Self>, f: impl FnOnce(&mut ChatMessageData)) {
        let Some(ix) = self.entries.iter().position(|e| e.msg.id.as_ref() == id) else { return };
        let mut msg = self.entries[ix].msg.clone();
        f(&mut msg);
        if msg != self.entries[ix].msg {
            self.update_entry(ix, msg, cx);
            cx.notify();
        }
    }

    /// Appends streamed text to message `id` (marking it streaming): only the markdown tail re-parses and only the
    /// changed blocks' rows re-lay out.
    pub fn append(&mut self, id: &str, text: &str, cx: &mut Context<Self>) {
        let Some(ix) = self.entries.iter().position(|e| e.msg.id.as_ref() == id) else { return };
        let entry = &mut self.entries[ix];
        let mut content = entry.msg.content.as_deref().unwrap_or("").to_string();
        content.push_str(text);
        entry.msg.content = Some(content.into());
        entry.msg.streaming = true;
        match &mut entry.doc {
            Doc::Live(doc) => {
                doc.append(text);
            }
            _ => entry.doc = Doc::Live(Box::new(MarkdownDoc::streaming(entry.msg.content.as_deref().unwrap_or("")))),
        }
        self.respliced(ix, cx);
        cx.notify();
    }

    /// Ends the stream of message `id`: the doc settles (dangling openers shown as typed), actions appear.
    pub fn finish(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(ix) = self.entries.iter().position(|e| e.msg.id.as_ref() == id) else { return };
        let entry = &mut self.entries[ix];
        entry.msg.streaming = false;
        if let Doc::Live(doc) = &mut entry.doc {
            doc.finish();
        }
        self.respliced(ix, cx);
        cx.notify();
    }

    pub fn set_typing(&mut self, typing: bool, cx: &mut Context<Self>) {
        if typing == self.typing {
            return;
        }
        if typing {
            self.add_typing(cx);
        } else {
            self.remove_typing();
        }
        cx.notify();
    }

    /// Scrolls to the newest content and follows it again (the "Jump to latest" button).
    pub fn jump_to_latest(&mut self, cx: &mut Context<Self>) {
        if self.auto_scroll {
            self.list.set_follow_mode(FollowMode::Tail);
        } else {
            self.list.scroll_to_end();
        }
        cx.notify();
    }

    // --- rows ------------------------------------------------------------------------------------------------------

    fn common_prefix(&self, messages: &[ChatMessageData]) -> Option<usize> {
        let n = self.entries.len();
        (messages.len() >= n && messages.iter().zip(&self.entries).all(|(m, e)| m.id == e.msg.id)).then_some(n)
    }

    fn typing_message() -> ChatMessageData {
        ChatMessageData::assistant(TYPING_ID).streaming(true).thinking(ThoughtTraceData::steps([ThoughtStep::new(
            "think",
            "Thinking…",
            ThoughtStatus::Active,
        )]))
    }

    fn add_typing(&mut self, cx: &mut App) {
        self.typing = true;
        self.push_entry(Self::typing_message(), cx);
    }

    fn remove_typing(&mut self) {
        self.typing = false;
        if self.entries.last().is_some_and(|e| e.msg.id.as_ref() == TYPING_ID) {
            let ix = self.entries.len() - 1;
            let (start, len) = self.entry_rows(ix);
            self.entries.pop();
            self.rows.drain(start..start + len);
            self.list.splice(start..start + len, 0);
            self.fix_empty_row();
        }
    }

    fn push_entry(&mut self, msg: ChatMessageData, cx: &mut App) {
        let extra = match &self.extra {
            Some(f) if msg.id.as_ref() != TYPING_ID => f(&msg, cx),
            _ => None,
        };
        let entry = Entry::new(msg, extra, cx);
        let ix = self.entries.len();
        let count = entry.parts.len();
        self.entries.push(entry);
        let at = self.rows.iter().position(|r| *r == Row::Footer).unwrap_or(self.rows.len());
        // The empty state goes away with the first message.
        let (at, removed) = if self.rows.first() == Some(&Row::Empty) { (0, 1) } else { (at, 0) };
        let new: Vec<Row> = (0..count).map(|part| Row::Part { entry: ix, part }).collect();
        self.rows.splice(at..at + removed, new);
        self.list.splice(at..at + removed, count);
    }

    /// The first row index of entry `ix` and its row count.
    fn entry_rows(&self, ix: usize) -> (usize, usize) {
        let start = self.rows.iter().position(|r| matches!(r, Row::Part { entry, .. } if *entry == ix));
        match start {
            Some(start) => {
                let len = self.rows[start..].iter().take_while(|r| matches!(r, Row::Part { entry, .. } if *entry == ix)).count();
                (start, len)
            }
            None => (self.rows.len(), 0),
        }
    }

    fn update_entry(&mut self, ix: usize, msg: ChatMessageData, cx: &mut App) {
        let entry = &mut self.entries[ix];
        let old = std::mem::replace(&mut entry.msg, msg);
        let new = &entry.msg;
        let extends = new.streaming
            && old.content.as_deref().is_some_and(|o| new.content.as_deref().is_some_and(|n| n.starts_with(o)));
        match (&mut entry.doc, extends) {
            (Doc::Live(doc), true) => {
                let old_len = old.content.as_deref().map_or(0, str::len);
                let content = new.content.clone().unwrap_or_default();
                doc.append(&content[old_len..]);
            }
            _ => entry.doc = Doc::for_message(new, cx),
        }
        if !new.streaming
            && let Doc::Live(doc) = &mut entry.doc
        {
            doc.finish();
            if let Some(content) = new.content.as_ref() {
                entry.doc = Doc::Cached(horizon_text::markdown(content, cx));
            }
        }
        if let Some(f) = self.extra.clone() {
            let entry = &mut self.entries[ix];
            entry.extra = f(&entry.msg, cx);
        }
        self.respliced(ix, cx);
    }

    /// Recomputes entry `ix`'s parts and splices only the rows that changed (common prefix and suffix kept).
    fn respliced(&mut self, ix: usize, cx: &App) {
        let new_parts = self.entries[ix].compute_parts(cx);
        let old_parts = std::mem::replace(&mut self.entries[ix].parts, new_parts);
        let new_parts = &self.entries[ix].parts;
        let prefix = old_parts.iter().zip(new_parts).take_while(|(a, b)| a == b).count();
        let max_suffix = old_parts.len().min(new_parts.len()) - prefix;
        let suffix = old_parts.iter().rev().zip(new_parts.iter().rev()).take(max_suffix).take_while(|(a, b)| a == b).count();
        let (start, _) = self.entry_rows(ix);
        let removed = old_parts.len() - prefix - suffix;
        let inserted = new_parts.len() - prefix - suffix;
        if removed == 0 && inserted == 0 {
            return;
        }
        let at = start + prefix;
        // Rows store part indices: rewrite this entry's rows from `at` on.
        let tail_rows: Vec<Row> = (prefix..new_parts.len()).map(|part| Row::Part { entry: ix, part }).collect();
        let old_tail = old_parts.len() - prefix;
        self.rows.splice(at..at + old_tail, tail_rows);
        self.list.splice(at..at + removed, inserted);
    }

    fn rebuild_rows(&mut self) {
        self.rows.clear();
        for (ix, entry) in self.entries.iter().enumerate() {
            self.rows.extend((0..entry.parts.len()).map(|part| Row::Part { entry: ix, part }));
        }
        if self.entries.is_empty() {
            self.rows.push(Row::Empty);
        }
        if self.footer.is_some() {
            self.rows.push(Row::Footer);
        }
        self.list.reset(self.rows.len());
        if self.auto_scroll {
            self.list.set_follow_mode(FollowMode::Tail);
        }
    }

    fn fix_empty_row(&mut self) {
        if self.entries.is_empty() && self.rows.first() != Some(&Row::Empty) {
            self.rows.insert(0, Row::Empty);
            self.list.splice(0..0, 1);
        }
    }

    fn child_id(&self, name: impl Into<SharedString>) -> ElementId {
        ElementId::NamedChild(Arc::new(ElementId::Name(self.id.clone())), name.into())
    }

    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let content = match self.rows.get(ix).copied() {
            Some(Row::Empty) => self.render_empty(window, cx),
            Some(Row::Footer) => match &self.footer {
                Some(footer) => div().pt(px(MESSAGE_GAP)).child(footer(window, cx)).into_any_element(),
                None => div().into_any_element(),
            },
            Some(Row::Part { entry, part }) => self.render_part(entry, part, window, cx),
            None => div().into_any_element(),
        };
        div().w_full().flex().justify_center().child(div().w_full().max_w(px(MAX_W)).px(px(16.)).child(content)).into_any_element()
    }

    fn render_part(&mut self, entry_ix: usize, part_ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(entry) = self.entries.get(entry_ix) else { return div().into_any_element() };
        let Some(&(part, _)) = entry.parts.get(part_ix) else { return div().into_any_element() };
        let msg_id = entry.msg.id.clone();
        let weak = cx.entity().downgrade();
        let on_feedback: OnFeedback = {
            let weak = weak.clone();
            let report = self.on_feedback.clone();
            let id = msg_id.clone();
            Rc::new(move |choice, window, cx| {
                weak.update(cx, |this, cx| {
                    if let Some(entry) = this.entries.iter_mut().find(|e| e.msg.id == id) {
                        entry.feedback = Some(choice);
                    }
                    cx.notify();
                })
                .ok();
                if let Some(report) = &report {
                    report(&id, choice, window, cx);
                }
            })
        };
        let on_retry: Option<Retry> = self.on_retry.clone().map(|f| {
            let id = msg_id.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| f(&id, window, cx)) as Retry
        });
        let hovered = self.hovered.as_ref().is_some_and(|(id, _)| *id == msg_id);
        let ctx = PartCtx {
            msg: &entry.msg,
            blocks: entry.doc.blocks(),
            assistant_name: self.assistant_name.clone(),
            on_copy: self.on_copy.clone(),
            on_retry: if entry.msg.id.as_ref() == TYPING_ID { None } else { on_retry },
            on_feedback,
            feedback: entry.feedback,
            actions: if hovered { ActionsShow::Shown } else { ActionsShow::Hidden },
            animated: self.animated,
        };
        let el = match (part, &entry.extra) {
            // Aligned with the message: under the user bubble (right, 85%), in the assistant column, centred for
            // system and tool turns.
            (Part::Extra, Some(view)) => {
                let holder = div().pt(px(PART_GAP)).flex();
                match entry.msg.role {
                    ChatRole::User => holder.justify_end().child(div().max_w(relative(0.85)).child(view.clone())),
                    ChatRole::Assistant => holder.pl(px(INDENT)).child(div().flex_1().min_w_0().child(view.clone())),
                    ChatRole::System | ChatRole::Tool => holder.justify_center().child(view.clone()),
                }
                .into_any_element()
            }
            _ => part_element(&ctx, part, window, cx),
        };
        let first_of_message = part_ix == 0 && entry_ix > 0;
        let is_assistant = entry.msg.role == ChatRole::Assistant;
        // One id per row (message id + part): rows of one message sharing an id would share hover state, which then
        // flips every frame (measured: 63 idle frames/s with the pointer over an answer).
        let row_name: SharedString = format!("row-{part_ix}").into();
        let row = div().id(ElementId::NamedChild(Arc::new(ElementId::Name(msg_id.clone())), row_name));
        let row = row.when(first_of_message, |this| this.pt(px(MESSAGE_GAP))).child(el);
        if !is_assistant {
            return row.into_any_element();
        }
        // The answer's actions show while any of its rows is under the pointer (web `group-hover`). The hovered row
        // is remembered, so a leave from one row never clears an enter on another (the order is not guaranteed).
        row.on_hover(move |&now, _, cx| {
            weak.update(cx, |this, cx| {
                let me = (msg_id.clone(), part_ix);
                let next = if now {
                    Some(me)
                } else if this.hovered.as_ref() == Some(&me) {
                    None
                } else {
                    return;
                };
                let shown = |h: &Option<(SharedString, usize)>| h.as_ref().map(|(id, _)| id.clone());
                let changed = shown(&this.hovered) != shown(&next);
                this.hovered = next;
                if changed {
                    cx.notify();
                }
            })
            .ok();
        })
        .into_any_element()
    }

    fn render_empty(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(empty) = &self.empty_state {
            return empty(window, cx);
        }
        let theme = cx.theme();
        let c = &theme.color;
        let (md, base) = (theme.text.md, theme.text.base);
        let suggestions = self.suggestions.iter().map(|s| {
            let s2 = s.clone();
            let handler = self.on_suggestion.clone();
            Button::new(self.child_id(format!("suggest-{s}")), s.clone()).size(Size::Sm).on_click(move |_, window, cx| {
                if let Some(handler) = &handler {
                    handler(&s2, window, cx);
                }
            })
        });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.))
            .px(px(24.))
            .py(px(48.))
            .child(
                div()
                    .size(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(theme.radius.card))
                    .bg(c.hover_2)
                    .child(Icon::new(IconName::Sparkles).size(px(20.)).color(c.fg_muted)),
            )
            .child(
                div()
                    .text_size(px(md.size))
                    .line_height(px(md.line_height))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg)
                    .child(format!("Ask {}", self.assistant_name)),
            )
            .child(
                div()
                    .max_w(px(320.))
                    .text_center()
                    .text_size(px(base.size))
                    .line_height(px(base.line_height))
                    .text_color(c.fg_muted)
                    .child("Describe a change, ask a question, or hand over a task."),
            )
            .child(div().mt(px(8.)).max_w(px(576.)).flex().flex_wrap().justify_center().gap(px(8.)).children(suggestions))
            .into_any_element()
    }
}

impl Render for ChatThread {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = cx.theme().color.surface;
        let following = self.auto_scroll && self.list.is_following_tail();
        let away = !following && !self.is_at_bottom();
        let rows = list(self.list.clone(), cx.processor(|this, ix, window, cx| this.render_row(ix, window, cx)))
            .pt(px(24.))
            .pb(px(24.))
            .size_full();
        let jump = away.then(|| {
            div().absolute().left_0().right_0().bottom(px(12.)).flex().justify_center().child(
                Button::new(self.child_id("jump"), "Jump to latest")
                    .size(Size::Sm)
                    .leading(IconName::ArrowDown)
                    .on_click(cx.listener(|this, _, _, cx| this.jump_to_latest(cx))),
            )
        });
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .bg(surface)
            .child(ScrollArea::virtualized(self.child_id("scroll"), self.list.clone()).flex_1().min_h_0().child(rows))
            .children(jump)
    }
}
