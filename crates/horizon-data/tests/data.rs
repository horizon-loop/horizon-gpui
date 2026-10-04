//! Data components: what a user can observe. Counter overflow labels, DeltaPill sign colours and formatting,
//! ResourceChip activation (pointer, Enter/Space, disabled, static states), AvatarStack overflow, initials and colour
//! hashing, animation gating (only live statuses animate, never under reduced motion), Sparkline geometry, and that
//! every component renders in a real window.

use gpui::{
    Context, InputEvent, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, point, px,
};
use horizon_core::prelude::*;
use horizon_core::{ControlState, Tone};
use horizon_data::{cat_for_name, initials};
use horizon_data::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

fn theme(cx: &mut TestAppContext, options: ThemeOptions) {
    cx.update(|cx| cx.set_global(Theme::new(options)));
}

/// A full key press: GPUI clicks the focused element on key-up (`simulate_keystrokes` sends key-downs only).
fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(
            KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }
                .to_platform_input(),
            cx,
        );
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    cx.run_until_parked();
}

fn tab(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
}

/// One clickable chip at the window origin; counts activations.
struct ChipHost {
    clicks: Rc<Cell<usize>>,
    disabled: bool,
    state: Option<ControlState>,
}

impl Render for ChipHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        let chip = ResourceChip::new("billing", "billing-api")
            .disabled(self.disabled)
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1));
        let chip = match self.state {
            Some(state) => chip.state(state),
            None => chip,
        };
        div().size_full().child(chip)
    }
}

fn chip_host(
    cx: &mut TestAppContext,
    disabled: bool,
    state: Option<ControlState>,
) -> (Rc<Cell<usize>>, &mut VisualTestContext) {
    theme(cx, ThemeOptions::new(ThemeName::Light));
    let clicks = Rc::new(Cell::new(0));
    let counter = clicks.clone();
    let (_, cx) = cx.add_window_view(move |_, _| ChipHost { clicks: counter, disabled, state });
    (clicks, cx)
}

#[gpui::test]
fn chip_click_activates(cx: &mut TestAppContext) {
    let (clicks, cx) = chip_host(cx, false, None);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    assert_eq!(clicks.get(), 1);
}

#[gpui::test]
fn chip_enter_and_space_activate_when_focused(cx: &mut TestAppContext) {
    let (clicks, cx) = chip_host(cx, false, None);
    tab(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_some()), "a clickable chip is a tab stop");
    press(cx, "enter");
    press(cx, "space");
    assert_eq!(clicks.get(), 2);
}

#[gpui::test]
fn disabled_chip_ignores_activation_and_takes_no_focus(cx: &mut TestAppContext) {
    let (clicks, cx) = chip_host(cx, true, None);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    tab(cx);
    press(cx, "enter");
    assert_eq!(clicks.get(), 0);
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
}

#[gpui::test]
fn static_state_chip_still_activates(cx: &mut TestAppContext) {
    // A static look (mocks) changes paint only; the chip stays a working button.
    let (clicks, cx) = chip_host(cx, false, Some(ControlState::Hover));
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    assert_eq!(clicks.get(), 1);
}

#[gpui::test]
fn chip_monogram_defaults_to_initials() {
    assert_eq!(ResourceChip::new("a", "payments-service").mark_text(), "PS");
    assert_eq!(ResourceChip::new("b", "data pipeline").monogram("DP").mark_text(), "DP");
    assert_eq!(ResourceChip::new("c", "ledger").mark_text(), "LE");
}

#[gpui::test]
fn counter_caps_at_max() {
    assert_eq!(Counter::new(9).label(), "9");
    assert_eq!(Counter::new(99).label(), "99");
    assert_eq!(Counter::new(250).label(), "99+");
    assert_eq!(Counter::new(42).max(9).label(), "9+");
    assert_eq!(Counter::new(0).label(), "0");
}

#[gpui::test]
fn delta_pill_colours_follow_the_sign_unless_toned() {
    assert_eq!(DeltaPill::new(12.4).effective_tone(), Tone::Success);
    assert_eq!(DeltaPill::new(-8.1).effective_tone(), Tone::Danger);
    assert_eq!(DeltaPill::new(0.).effective_tone(), Tone::Neutral);
    assert_eq!(DeltaPill::new(-18.).tone(Tone::Success).effective_tone(), Tone::Success);
    assert_eq!(DeltaPill::new(-8.1).percent(), "8.1%");
    assert_eq!(DeltaPill::new(22.5).percent(), "22.5%");
    assert_eq!(DeltaPill::new(-18.).percent(), "18.0%");
}

#[gpui::test]
fn avatar_stack_counts_the_overflow() {
    let people = ["Ada Lovelace", "Grace Hopper", "Alan Turing", "Edsger Dijkstra", "Barbara Liskov", "Donald Knuth"];
    assert_eq!(AvatarStack::new(people).max(4).extra(), 2);
    assert_eq!(AvatarStack::new(people).extra(), 3, "max defaults to 3");
    assert_eq!(AvatarStack::new(people[..2].iter().copied()).extra(), 0);
}

#[gpui::test]
fn initials_and_colours_are_deterministic() {
    assert_eq!(initials("Ada Lovelace"), "AL");
    assert_eq!(initials("payments-service"), "PS");
    assert_eq!(initials("Apollo"), "AP");
    assert_eq!(cat_for_name("Ada Lovelace"), cat_for_name("Ada Lovelace"));
    // Web hash (`h * 31 + codepoint`, u32): six names spread over at least four colours, as the Initials story shows.
    let names = ["Ada Lovelace", "Grace Hopper", "Alan Turing", "Edsger Dijkstra", "Barbara Liskov", "Donald Knuth"];
    let mut cats: Vec<_> = names.iter().map(|name| cat_for_name(name)).collect();
    cats.dedup();
    assert!(cats.len() >= 4, "{cats:?}");
}

#[gpui::test]
fn only_live_statuses_animate_and_never_under_reduced_motion(cx: &mut TestAppContext) {
    theme(cx, ThemeOptions::new(ThemeName::Light));
    cx.update(|cx| {
        for status in DotStatus::ALL {
            assert_eq!(StatusDot::new(status).animates(cx), status.is_live(), "{status:?}");
            assert!(!StatusDot::new(status).pulse(false).animates(cx));
        }
        assert!(StatusPill::new(PillStatus::Syncing, "Syncing").animates(cx));
        assert!(StatusPill::new(PillStatus::Ai, "Apollo").animates(cx));
        assert!(!StatusPill::new(PillStatus::Ok, "Synced").animates(cx));
        assert!(!StatusPill::new(PillStatus::Ai, "Apollo").animate(false).animates(cx));
        assert!(Sparkline::new(vec![1., 2., 3.]).animates(cx));
        assert!(!Sparkline::new(vec![1., 2., 3.]).fill_width().animates(cx), "fluid sparklines never draw in");
        assert!(!Sparkline::new(vec![1., 2., 3.]).animate(false).animates(cx));
    });
    theme(cx, ThemeOptions::new(ThemeName::Light).reduced_motion(true));
    cx.update(|cx| {
        assert!(!StatusDot::new(DotStatus::Running).animates(cx));
        assert!(!StatusPill::new(PillStatus::Syncing, "Syncing").animates(cx));
        assert!(!Sparkline::new(vec![1., 2., 3.]).animates(cx));
    });
}

#[gpui::test]
fn status_pill_joins_label_and_detail() {
    assert_eq!(StatusPill::new(PillStatus::Ok, "Synced").text(), "Synced");
    assert_eq!(StatusPill::new(PillStatus::Ok, "Synced").detail("2 min ago").text(), "Synced · 2 min ago");
}

#[gpui::test]
fn sparkline_points_follow_the_web_geometry() {
    // PAD 3, x from 3 to width - 3, the max at the top pad, the min at the bottom pad.
    let pts = Sparkline::points(&[0., 10., 5.], 120., 32.);
    assert_eq!(pts, vec![(3., 29.), (60., 3.), (117., 16.)]);
    // A flat series sits on the bottom pad (span falls back to 1).
    assert_eq!(Sparkline::points(&[4., 4.], 64., 16.), vec![(3., 13.), (61., 13.)]);
}

#[gpui::test]
fn stat_spark_tone_follows_the_delta() {
    assert_eq!(Stat::new("Requests", "1.2M").delta(12.4).spark_tone(), Tone::Success);
    assert_eq!(Stat::new("p95", "182").delta(-4.2).spark_tone(), Tone::Danger);
    assert_eq!(Stat::new("Errors", "0.8").delta(3.1).tone(Tone::Danger).spark_tone(), Tone::Danger);
    assert_eq!(Stat::new("Queue", "4").spark_tone(), Tone::Success);
}

/// Every component, every status, in one window: renders without panicking, animated ones included.
struct Gallery;

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .size_full()
            .children(AvatarSize::ALL.map(|size| Avatar::new("Ada Lovelace").size(size).presence(Presence::Busy)))
            .child(Avatar::new("Apollo").bot(true))
            .child(AvatarStack::new(["A B", "C D", "E F", "G H"]).max(2))
            .child(Counter::new(250).tone(Tone::Accent))
            .child(DeltaPill::new(-8.1).value("342ms").tone(Tone::Ai))
            .children(DotStatus::ALL.map(|status| StatusDot::new(status).label(status.name())))
            .children(PillStatus::ALL.map(|status| StatusPill::new(status, format!("{status:?}")).detail("now")))
            .child(ResourceChip::new("chip", "web-console").state(ControlState::Focused).on_click(|_, _, _| {}))
            .child(Sparkline::new(vec![1., 3., 2., 5.]).tone(Tone::Ai))
            .child(div().w(px(200.)).child(Stat::new("Tokens", "184,203").delta(8.1).spark(vec![1., 2., 3.])))
    }
}

#[gpui::test]
fn every_component_renders(cx: &mut TestAppContext) {
    theme(cx, ThemeOptions::new(ThemeName::Dark));
    let (_, cx) = cx.add_window_view(|_, _| Gallery);
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}
