//! Behaviour of the message components: ChatThread rows, streaming, typing, empty state; ChatMessage retry and
//! feedback; CodeBlock copy / apply; Markdown links; StreamedAnswer follow-ups and done.

use gpui::{
    AppContext, Context, InputEvent, Entity, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement,
    Render, SharedString, Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};
use horizon_chat::prelude::*;
use horizon_core::prelude::*;
use horizon_text::Language;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn theme(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light))));
}

fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(
            KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    cx.run_until_parked();
}

fn tab(cx: &mut VisualTestContext, times: usize) {
    for _ in 0..times {
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
    }
}

/// A view rendering whatever the closure builds.
struct Host<F: Fn(&mut Window, &mut gpui::App) -> gpui::AnyElement + 'static>(F);

impl<F: Fn(&mut Window, &mut gpui::App) -> gpui::AnyElement + 'static> Render for Host<F> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child((self.0)(window, cx))
    }
}

fn host<F: Fn(&mut Window, &mut gpui::App) -> gpui::AnyElement + 'static>(
    cx: &mut TestAppContext,
    f: F,
) -> &mut VisualTestContext {
    theme(cx);
    let (_, cx) = cx.add_window_view(move |_, _| Host(f));
    cx.run_until_parked();
    cx
}

fn thread(cx: &mut TestAppContext, messages: Vec<ChatMessageData>) -> (Entity<ChatThread>, &mut VisualTestContext) {
    theme(cx);
    let (thread, cx) = cx.add_window_view(move |_, cx| ChatThread::new("t", cx).messages(messages, cx));
    cx.run_until_parked();
    (thread, cx)
}

fn rows(thread: &Entity<ChatThread>, cx: &mut VisualTestContext) -> usize {
    thread.read_with(cx, |t, _| t.list_state().item_count())
}

const ANSWER: &str = "First paragraph.\n\n- one\n- two\n\nLast paragraph.";

// --- ChatThread ----------------------------------------------------------------------------------------------------

#[gpui::test]
fn a_thread_shows_one_row_per_message_part(cx: &mut TestAppContext) {
    let (thread, cx) = thread(
        cx,
        vec![
            ChatMessageData::user("u1", "Hi"),
            ChatMessageData::system("s1", "Apollo joined"),
            // header + 3 blocks (paragraph, list, paragraph) + actions
            ChatMessageData::assistant("a1").content(ANSWER),
        ],
    );
    assert_eq!(rows(&thread, cx), 1 + 1 + 5);
}

#[gpui::test]
fn streaming_appends_grow_the_answer_and_finish_adds_actions(cx: &mut TestAppContext) {
    let (thread, cx) = thread(cx, vec![ChatMessageData::user("u1", "Hi"), ChatMessageData::assistant("a1").streaming(true)]);
    // user + header + waiting caret
    assert_eq!(rows(&thread, cx), 3);
    thread.update(cx, |t, cx| t.append("a1", "First para", cx));
    assert_eq!(rows(&thread, cx), 3, "the caret row became the first block");
    thread.update(cx, |t, cx| t.append("a1", "graph.\n\n- one\n", cx));
    assert_eq!(rows(&thread, cx), 4, "a list block arrived");
    thread.update(cx, |t, cx| t.append("a1", "- two\n\nLast paragraph.", cx));
    assert_eq!(rows(&thread, cx), 5);
    let content = thread.read_with(cx, |t, _| t.message_list().last().and_then(|m| m.content.clone()));
    assert_eq!(content.as_deref(), Some(ANSWER));
    thread.update(cx, |t, cx| t.finish("a1", cx));
    assert_eq!(rows(&thread, cx), 6, "the actions row appears when the stream ends");
    cx.run_until_parked();
}

#[gpui::test]
fn set_messages_matches_ids_and_extends_streams(cx: &mut TestAppContext) {
    let (thread, cx) = thread(cx, vec![ChatMessageData::user("u1", "Hi")]);
    let streaming = |text: &str| ChatMessageData::assistant("a1").content(text.to_string()).streaming(true);
    thread.update(cx, |t, cx| t.set_messages([ChatMessageData::user("u1", "Hi"), streaming("One.")], cx));
    assert_eq!(rows(&thread, cx), 3);
    thread.update(cx, |t, cx| t.set_messages([ChatMessageData::user("u1", "Hi"), streaming("One.\n\nTwo.")], cx));
    assert_eq!(rows(&thread, cx), 4);
    // A different conversation replaces everything.
    thread.update(cx, |t, cx| t.set_messages([ChatMessageData::user("x", "New")], cx));
    assert_eq!(rows(&thread, cx), 1);
}

#[gpui::test]
fn typing_adds_and_removes_the_placeholder(cx: &mut TestAppContext) {
    let (thread, cx) = thread(cx, vec![ChatMessageData::user("u1", "Hi")]);
    thread.update(cx, |t, cx| t.set_typing(true, cx));
    // header + thinking + waiting caret
    assert_eq!(rows(&thread, cx), 4);
    assert_eq!(thread.read_with(cx, |t, _| t.message_list().count()), 1, "the placeholder is not a message");
    thread.update(cx, |t, cx| t.push(ChatMessageData::user("u2", "More"), cx));
    assert_eq!(rows(&thread, cx), 5, "a new message goes before the placeholder");
    thread.update(cx, |t, cx| t.set_typing(false, cx));
    assert_eq!(rows(&thread, cx), 2);
}

/// A host card under a message: renders its status, counts its renders.
struct Card {
    status: SharedString,
    renders: Rc<Cell<usize>>,
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div().h(px(40.)).child(self.status.clone())
    }
}

#[gpui::test]
fn message_extras_add_one_row_and_update_without_a_splice(cx: &mut TestAppContext) {
    theme(cx);
    let renders = Rc::new(Cell::new(0));
    let cards: Rc<RefCell<Vec<Entity<Card>>>> = Rc::default();
    let (thread, cx) = cx.add_window_view({
        let (renders, cards) = (renders.clone(), cards.clone());
        move |_, cx| {
            ChatThread::new("t", cx)
                .messages([ChatMessageData::user("u1", "Hi"), ChatMessageData::user("c1", "C1: denser")], cx)
                .message_extra(
                    move |msg, cx| {
                        (msg.id.as_ref() != "u1").then(|| {
                            let card = cx.new(|_| Card { status: "sent".into(), renders: renders.clone() });
                            cards.borrow_mut().push(card.clone());
                            card.into()
                        })
                    },
                    cx,
                )
        }
    });
    cx.run_until_parked();
    assert_eq!(rows(&thread, cx), 3, "u1, c1 and c1's card");
    assert!(renders.get() >= 1, "the card rendered");
    // A pushed message gets its card; the typing placeholder never asks.
    thread.update(cx, |t, cx| {
        t.push(ChatMessageData::assistant("a1").content("Done."), cx);
        t.set_typing(true, cx);
    });
    cx.run_until_parked();
    assert_eq!(cards.borrow().len(), 2);
    // header + block + actions + card, then the placeholder (3 rows)
    assert_eq!(rows(&thread, cx), 3 + 4 + 3);
    thread.update(cx, |t, cx| t.set_typing(false, cx));

    // The card changes by notifying itself: same rows, new content, no message diff.
    let before = rows(&thread, cx);
    let card = cards.borrow()[0].clone();
    let renders_before = renders.get();
    card.update(cx, |card, cx| {
        card.status = "done".into();
        cx.notify();
    });
    thread.update(cx, |t, _| t.remeasure_extra("c1"));
    cx.run_until_parked();
    assert_eq!(rows(&thread, cx), before);
    assert!(renders.get() > renders_before, "the card re-rendered");
    assert_eq!(cards.borrow().len(), 2, "no card was rebuilt");
    assert_eq!(card.read_with(cx, |c, _| c.status.clone()), "done");
}

#[gpui::test]
fn empty_state_reports_the_chosen_suggestion(cx: &mut TestAppContext) {
    theme(cx);
    let chosen = Rc::new(RefCell::new(None::<SharedString>));
    let sink = chosen.clone();
    let (thread, cx) = cx.add_window_view(move |_, cx| {
        let sink = sink.clone();
        ChatThread::new("t", cx).suggestions(["Explain", "Test"]).on_suggestion(move |s, _, _| *sink.borrow_mut() = Some(s.clone()))
    });
    cx.run_until_parked();
    assert_eq!(rows(&thread, cx), 1, "the empty state is one row");
    tab(cx, 2);
    press(cx, "enter");
    assert_eq!(chosen.borrow().as_deref(), Some("Test"));
}

// --- ChatMessage ---------------------------------------------------------------------------------------------------

#[gpui::test]
fn retry_on_a_failed_answer(cx: &mut TestAppContext) {
    let retried = Rc::new(Cell::new(0));
    let count = retried.clone();
    let cx = host(cx, move |_, _| {
        let count = count.clone();
        ChatMessage::new(ChatMessageData::assistant("a").error("No response."))
            .on_retry(move |_, _| count.set(count.get() + 1))
            .into_any_element()
    });
    tab(cx, 1);
    press(cx, "enter");
    assert_eq!(retried.get(), 1);
}

#[gpui::test]
fn feedback_buttons_report_and_stay_selected(cx: &mut TestAppContext) {
    let got = Rc::new(RefCell::new(Vec::new()));
    let sink = got.clone();
    let cx = host(cx, move |_, _| {
        let sink = sink.clone();
        ChatMessage::new(ChatMessageData::assistant("a").content("Done."))
            .on_feedback(move |v, _, _| sink.borrow_mut().push(v))
            .into_any_element()
    });
    // Copy, Good, Bad (no Retry without on_retry).
    tab(cx, 2);
    press(cx, "enter");
    tab(cx, 1);
    press(cx, "space");
    assert_eq!(*got.borrow(), vec![Feedback::Up, Feedback::Down]);
}

// --- CodeBlock -----------------------------------------------------------------------------------------------------

#[gpui::test]
fn copy_writes_the_code_and_reports_it(cx: &mut TestAppContext) {
    let copied = Rc::new(RefCell::new(None::<SharedString>));
    let sink = copied.clone();
    let cx = host(cx, move |_, _| {
        let sink = sink.clone();
        CodeBlock::new("c", "val x = 1")
            .language(Language::Kotlin)
            .on_copy(move |code, _, _| *sink.borrow_mut() = Some(code.clone()))
            .into_any_element()
    });
    tab(cx, 1);
    press(cx, "enter");
    assert_eq!(copied.borrow().as_deref(), Some("val x = 1"));
    assert_eq!(cx.read_from_clipboard().and_then(|c| c.text()).as_deref(), Some("val x = 1"));
}

#[gpui::test]
fn apply_and_insert_buttons_and_applied_hides_apply(cx: &mut TestAppContext) {
    let applied = Rc::new(Cell::new(false));
    let calls = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let (flag, sink) = (applied.clone(), calls.clone());
    let cx = host(cx, move |_, _| {
        let (a, b) = (sink.clone(), sink.clone());
        CodeBlock::new("c", "x")
            .on_insert(move |_, _, _| a.borrow_mut().push("insert"))
            .on_apply(move |_, _, _| b.borrow_mut().push("apply"))
            .applied(flag.get())
            .into_any_element()
    });
    // Copy, Insert, Apply.
    tab(cx, 2);
    press(cx, "enter");
    tab(cx, 1);
    press(cx, "enter");
    assert_eq!(*calls.borrow(), vec!["insert", "apply"]);
    applied.set(true);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    calls.borrow_mut().clear();
    // Focus is on Apply, which is gone: the next tab stops are Copy, Insert, then Copy again.
    tab(cx, 3);
    press(cx, "enter");
    assert!(!calls.borrow().contains(&"apply"), "applied blocks have no Apply button");
}

// --- Markdown ------------------------------------------------------------------------------------------------------

#[gpui::test]
fn safe_links_open_and_unsafe_ones_are_text(cx: &mut TestAppContext) {
    let cx = host(cx, |_, _| Markdown::new("m", "[docs](https://example.com/docs)").into_any_element());
    cx.simulate_click(point(px(8.), px(8.)), Modifiers::none());
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));

    let mut app = TestAppContext::single();
    theme(&mut app);
    let (_, cx2) = app.add_window_view(|_, _| Host(|_, _| Markdown::new("m", "[docs](javascript:alert(1))").into_any_element()));
    cx2.run_until_parked();
    cx2.simulate_click(point(px(8.), px(8.)), Modifiers::none());
    assert_eq!(cx2.opened_url(), None);
}

// --- StreamedAnswer ------------------------------------------------------------------------------------------------

#[gpui::test]
fn follow_ups_report_and_done_fires_when_the_stream_ends(cx: &mut TestAppContext) {
    let streaming = Rc::new(Cell::new(true));
    let done = Rc::new(Cell::new(0));
    let picked = Rc::new(RefCell::new(None::<SharedString>));
    let (flag, done_sink, pick_sink) = (streaming.clone(), done.clone(), picked.clone());
    let cx = host(cx, move |_, _| {
        let (d, p) = (done_sink.clone(), pick_sink.clone());
        StreamedAnswer::new("s", "All tests pass.")
            .streaming(flag.get())
            .follow_ups(["Open the PR"])
            .on_follow_up(move |q, _, _| *p.borrow_mut() = Some(q.clone()))
            .on_done(move |_, _| d.set(d.get() + 1))
            .w(px(400.))
            .into_any_element()
    });
    tab(cx, 1);
    press(cx, "enter");
    assert_eq!(*picked.borrow(), None, "no follow-ups while streaming");
    assert_eq!(done.get(), 0);
    streaming.set(false);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(done.get(), 1, "done fires once the stream ends");
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(done.get(), 1, "and only once");
    tab(cx, 1);
    press(cx, "enter");
    assert_eq!(picked.borrow().as_deref(), Some("Open the PR"));
}

// --- follow the tail -----------------------------------------------------------------------------------------------

fn redraw(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

#[gpui::test]
fn a_streaming_reply_keeps_the_thread_at_the_bottom_until_the_reader_scrolls_up(cx: &mut TestAppContext) {
    let mut messages: Vec<ChatMessageData> = (0..120)
        .map(|i| if i % 2 == 0 { ChatMessageData::user(format!("u{i}"), "Question?") } else { ChatMessageData::assistant(format!("a{i}")).content("An answer.\n\n- one\n- two") })
        .collect();
    messages.push(ChatMessageData::assistant("live").streaming(true));
    let (thread, cx) = thread(cx, messages);
    redraw(cx);
    let at_end = |thread: &Entity<ChatThread>, cx: &mut VisualTestContext| Some(thread.read_with(cx, |t, _| t.is_at_bottom()));
    assert_eq!(at_end(&thread, cx), Some(true), "opens at the newest message");
    for chunk in ["First ", "paragraph.\n\n", "- a\n- b\n\n", "```kotlin\nval x = 1\n", "val y = 2\n```\n\nDone."] {
        thread.update(cx, |t, cx| t.append("live", chunk, cx));
        redraw(cx);
        assert_eq!(at_end(&thread, cx), Some(true), "follows the tail after {chunk:?}");
    }
    // The reader scrolls up: new text no longer moves the view.
    thread.update(cx, |t, _| t.list_state().scroll_by(px(-400.)));
    redraw(cx);
    let top = thread.read_with(cx, |t, _| { let o = t.list_state().logical_scroll_top(); (o.item_ix, o.offset_in_item) });
    thread.update(cx, |t, cx| t.append("live", " More text.\n\nAnother paragraph.", cx));
    redraw(cx);
    assert_eq!(at_end(&thread, cx), Some(false));
    assert_eq!(thread.read_with(cx, |t, _| { let o = t.list_state().logical_scroll_top(); (o.item_ix, o.offset_in_item) }), top, "the reader's position holds");
    // Jump to latest follows again.
    thread.update(cx, |t, cx| t.jump_to_latest(cx));
    redraw(cx);
    thread.update(cx, |t, cx| t.append("live", " And more.", cx));
    redraw(cx);
    assert_eq!(at_end(&thread, cx), Some(true));
}
