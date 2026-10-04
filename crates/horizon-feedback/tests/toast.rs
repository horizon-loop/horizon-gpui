//! Toasts: queue order, replacing by id, the toaster's `max`, auto-dismiss, pause while hovered, dismiss and exit,
//! promise swaps.

mod common;

use common::*;
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext, point, px};
use horizon_core::Tone;
use horizon_feedback::{ToastOptions, ToastStore, Toaster, Toasts, toast};
use std::time::Duration;

fn setup(cx: &mut TestAppContext, max: usize) -> (VisualTestContext, Entity<Toasts>) {
    let cx = window(cx, move |_, cx| cx.new(|cx| Toaster::new(cx).max(max)).into());
    let mut cx = cx;
    let store = cx.update(|_, cx| ToastStore::entity(cx));
    (cx, store)
}

/// `(title, leaving)` of every queued toast, oldest first.
fn queue(cx: &mut VisualTestContext, store: &Entity<Toasts>) -> Vec<(String, bool)> {
    cx.update(|_, cx| store.read(cx).entries().iter().map(|e| (e.options.title.to_string(), e.leaving)).collect())
}

fn show(cx: &mut VisualTestContext, options: ToastOptions) -> gpui::SharedString {
    let id = cx.update(|_, cx| toast::show(options, cx));
    draw(cx);
    id
}

#[gpui::test]
fn queue_replace_and_max(cx: &mut TestAppContext) {
    let (mut cx, store) = setup(cx, 3);
    let cx = &mut cx;
    show(cx, ToastOptions::new("one"));
    show(cx, ToastOptions::new("two").id("build"));
    show(cx, ToastOptions::new("three"));
    assert_eq!(queue(cx, &store), [("one".into(), false), ("two".into(), false), ("three".into(), false)]);

    // Reusing an id replaces that toast in place.
    show(cx, ToastOptions::new("two again").id("build").tone(Tone::Success));
    assert_eq!(queue(cx, &store).iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["one", "two again", "three"]);
    let revision = cx.update(|_, cx| store.read(cx).entries()[1].revision);
    assert_eq!(revision, 1);

    // The toaster keeps the newest `max`.
    show(cx, ToastOptions::new("four"));
    assert_eq!(queue(cx, &store).iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["two again", "three", "four"]);
}

#[gpui::test]
fn auto_dismiss_after_duration_then_exit(cx: &mut TestAppContext) {
    let (mut cx, store) = setup(cx, 5);
    let cx = &mut cx;
    show(cx, ToastOptions::new("saved"));
    show(cx, ToastOptions::new("sticky").duration(None));
    advance(cx, 4_900);
    assert_eq!(queue(cx, &store), [("saved".into(), false), ("sticky".into(), false)]);
    advance(cx, 200);
    assert_eq!(queue(cx, &store), [("saved".into(), true), ("sticky".into(), false)], "fades out at 5 s");
    advance(cx, 200);
    assert_eq!(queue(cx, &store), [("sticky".into(), false)], "removed after the exit");
    advance(cx, 60_000);
    assert_eq!(queue(cx, &store), [("sticky".into(), false)], "no duration: stays until dismissed");
}

#[gpui::test]
fn hover_pauses_the_clock_and_resumes_with_the_time_left(cx: &mut TestAppContext) {
    let (mut cx, store) = setup(cx, 5);
    let cx = &mut cx;
    let id = show(cx, ToastOptions::new("deploying").description("main to production"));
    advance(cx, 3_000);
    let card = cx.debug_bounds(selector("hz-toast-", &id)).expect("toast painted").center();
    hover(cx, card);
    assert!(cx.update(|_, cx| !store.read(cx).entries()[0].clock_running()));
    advance(cx, 20_000);
    assert_eq!(queue(cx, &store), [("deploying".into(), false)], "held while hovered");

    hover(cx, point(px(700.), px(500.)));
    assert!(cx.update(|_, cx| store.read(cx).entries()[0].clock_running()));
    advance(cx, 1_900);
    assert_eq!(queue(cx, &store), [("deploying".into(), false)], "2 s were left");
    advance(cx, 200);
    assert_eq!(queue(cx, &store), [("deploying".into(), true)]);
}

#[gpui::test]
fn dismiss_one_and_all(cx: &mut TestAppContext) {
    let (mut cx, store) = setup(cx, 5);
    let cx = &mut cx;
    let a = show(cx, ToastOptions::new("a").duration(None));
    show(cx, ToastOptions::new("b").duration(None));
    cx.update(|_, cx| toast::dismiss(&a, cx));
    draw(cx);
    assert_eq!(queue(cx, &store), [("a".into(), true), ("b".into(), false)]);
    advance(cx, 200);
    assert_eq!(queue(cx, &store), [("b".into(), false)]);
    cx.update(|_, cx| toast::dismiss_all(cx));
    advance(cx, 200);
    assert!(queue(cx, &store).is_empty());
}

#[gpui::test]
fn the_dismiss_button_closes_its_toast(cx: &mut TestAppContext) {
    let (mut cx, store) = setup(cx, 5);
    let cx = &mut cx;
    let id = show(cx, ToastOptions::new("Pushed 3 commits").duration(None));
    let dismiss = cx.debug_bounds(selector("hz-toast-dismiss-", &id)).expect("dismiss painted").center();
    click(cx, dismiss);
    assert_eq!(queue(cx, &store), [("Pushed 3 commits".into(), true)]);
    advance(cx, 200);
    assert!(queue(cx, &store).is_empty());
}

#[gpui::test]
fn promise_swaps_loading_for_the_outcome(cx: &mut TestAppContext) {
    let (mut cx, store) = setup(cx, 5);
    let cx = &mut cx;
    let work = cx.executor().timer(Duration::from_secs(60));
    let _task = cx.update(|_, cx| {
        toast::promise(
            async move {
                work.await;
                Ok::<u32, ()>(7)
            },
            "Deploying…",
            "Deployed",
            "Deploy failed",
            cx,
        )
    });
    draw(cx);
    assert_eq!(queue(cx, &store), [("Deploying…".into(), false)]);
    advance(cx, 59_000);
    assert_eq!(queue(cx, &store), [("Deploying…".into(), false)], "loading never auto-dismisses");
    advance(cx, 1_100);
    assert_eq!(queue(cx, &store), [("Deployed".into(), false)], "swapped in place");
    let tone = cx.update(|_, cx| store.read(cx).entries()[0].options.tone);
    assert_eq!(tone, Tone::Success);
    advance(cx, 4_700);
    assert_eq!(queue(cx, &store), [("Deployed".into(), false)]);
    advance(cx, 1_000);
    assert!(queue(cx, &store).is_empty(), "the outcome auto-dismisses");
}

/// `debug_bounds` keys are `&'static str`; leak the few test keys.
fn selector(prefix: &str, id: &str) -> &'static str {
    Box::leak(format!("{prefix}{id}").into_boxed_str())
}
