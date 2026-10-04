//! Gallery section for `horizon-data` (cargo feature `data`): every data component in its states. Owned by the data
//! slice; see `crate::registry`. One page, one short row per demo (the page is a virtualized list).
//!
//! Everything that animates (StatusDot pulses, the StatusPill spin and shimmer, the Sparkline draw-in) lives in one
//! "Play animations" row, so the page idles at 0 frames; every other row renders the components' resting looks
//! (`pulse(false)`, `animate(false)`).

use crate::registry::{Page, Section};
use gpui::{
    App, AppContext, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};
use horizon_core::Tone;
use horizon_core::prelude::*;
use horizon_data::prelude::*;

pub const SECTIONS: &[Section] = &[Section { id: "data", title: "Data display", build: data }];

const PEOPLE: [&str; 6] = ["Ada Lovelace", "Grace Hopper", "Alan Turing", "Edsger Dijkstra", "Barbara Liskov", "Donald Knuth"];
const UP: [f32; 20] = [4., 6., 5., 8., 7., 9., 8., 11., 10., 9., 12., 14., 13., 12., 15., 14., 17., 16., 19., 21.];
const DOWN: [f32; 12] = [22., 21., 23., 20., 19., 21., 18., 17., 18., 16., 15., 14.];
const SPIKY: [f32; 13] = [3., 4., 3., 9., 4., 3., 5., 12., 4., 3., 4., 8., 3.];

/// A wrapping row of demos.
fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(12.))
}

fn data(page: &mut Page, _window: &mut Window, cx: &mut App) {
    let motion = cx.new(|_| Motion { playing: false });
    page.note("People, counts, statuses and metrics. Animations play only behind the toggle below.");
    page.demo("Animations (isolated views; nothing draws while paused)", move |_, _| motion.clone());
    // Clickable chips first: the gallery's live hover targets sit in the first viewport.
    chips(page);
    people(page);
    counts(page);
    statuses(page);
    metrics(page);
}

/// The page's only animated row: pulses, the syncing spin, the AI shimmer and a sparkline draw-in, all in isolated
/// cached views, rendered only while playing.
struct Motion {
    playing: bool,
}

impl Render for Motion {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        let toggle = Button::new("data-motion", if playing { "Pause" } else { "Play animations" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.playing = !this.playing;
                cx.notify();
            }));
        let animated = playing.then(|| {
            row()
                .gap(px(16.))
                .child(StatusDot::new(DotStatus::Running).label("Running"))
                .child(StatusDot::new(DotStatus::Ai).label("Apollo"))
                .child(StatusDot::new(DotStatus::Syncing).label("Syncing"))
                .child(StatusPill::new(PillStatus::Syncing, "Syncing").detail("4 queued"))
                .child(StatusPill::new(PillStatus::Ai, "Apollo").detail("acting"))
                .child(Sparkline::new(&UP[..]).id("draw-in").tone(Tone::Accent))
        });
        row().child(toggle).children(animated)
    }
}

fn people(page: &mut Page) {
    page.heading("Avatar", Some("Initials on a colour hashed from the name; presence dots; agents on the AI gradient."));
    page.demo("Sizes", |_, _| {
        row().children(AvatarSize::ALL.into_iter().zip(PEOPLE).map(|(size, name)| {
            Avatar::new(name).size(size).presence(Presence::Online)
        }))
    });
    page.demo("Presence and agents", |_, _| {
        row()
            .child(Avatar::new("Ada Lovelace").size(AvatarSize::S32).presence(Presence::Online))
            .child(Avatar::new("Alan Turing").size(AvatarSize::S32).presence(Presence::Busy))
            .child(Avatar::new("Grace Hopper").size(AvatarSize::S32).presence(Presence::Away))
            .child(Avatar::new("Donald Knuth").size(AvatarSize::S32).presence(Presence::Offline))
            .children(AvatarSize::ALL.map(|size| Avatar::new("Apollo").bot(true).size(size)))
    });
    page.heading("AvatarStack", Some("Overlapping avatars with a +N chip beyond `max`."));
    page.demo("Sizes and overflow", |_, _| {
        row()
            .gap(px(24.))
            .child(AvatarStack::new(PEOPLE).max(4).size(AvatarSize::S32))
            .child(AvatarStack::new(PEOPLE).max(2).size(AvatarSize::S24))
            .children(
                [AvatarSize::S20, AvatarSize::S24, AvatarSize::S32, AvatarSize::S40]
                    .map(|size| AvatarStack::new(PEOPLE[..3].iter().copied()).size(size)),
            )
    });
}

fn counts(page: &mut Page) {
    page.heading("Counter", Some("Count bubbles for tabs and lists; counts above `max` read `max+`."));
    page.demo("Tones and overflow", |_, _| {
        row()
            .child(Counter::new(3))
            .child(Counter::new(12).tone(Tone::Accent))
            .child(Counter::new(7).tone(Tone::Danger))
            .child(Counter::new(42))
            .child(Counter::new(250))
            .child(Counter::new(42).max(9).tone(Tone::Accent))
    });
    page.demo("In context", |_, cx| {
        let theme = cx.theme();
        let (md, fg) = (theme.text.md, theme.color.fg);
        let item = |icon, label: &'static str, counter| {
            div().flex().items_center().gap(px(6.)).child(Icon::new(icon)).child(label).child(counter)
        };
        row()
            .gap(px(20.))
            .text_size(px(md.size))
            .line_height(px(md.line_height))
            .text_color(fg)
            .child(item(IconName::GitBranch, "Changes", Counter::new(12).tone(Tone::Accent)))
            .child(item(IconName::Bell, "Problems", Counter::new(4).tone(Tone::Danger)))
            .child(item(IconName::Play, "Runs", Counter::new(2)))
    });
    page.heading("DeltaPill", Some("A value and its change; colour follows the sign unless a tone is set."));
    page.demo("By sign and tone", |_, _| {
        row()
            .child(DeltaPill::new(12.4).value("1.2M"))
            .child(DeltaPill::new(-8.1).value("342ms"))
            .child(DeltaPill::new(0.).value("4"))
            .child(DeltaPill::new(0.4).value("98%").tone(Tone::Ai))
            .child(DeltaPill::new(22.5).value("512").tone(Tone::Accent))
            .child(DeltaPill::new(3.2).value("14").tone(Tone::Warning))
            .child(DeltaPill::new(4.2))
            .child(DeltaPill::new(-2.7))
    });
}

fn statuses(page: &mut Page) {
    page.heading("StatusDot", Some("8px status with a label; running, ai and syncing pulse (see Play above)."));
    page.demo("Statuses", |_, _| {
        row()
            .gap(px(16.))
            .children(DotStatus::ALL.map(|status| StatusDot::new(status).pulse(false).label(status.name())))
    });
    page.demo("Service list", |_, _| {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(10.))
            .child(StatusDot::new(DotStatus::Success).label("billing-api · eu-west"))
            .child(StatusDot::new(DotStatus::Syncing).pulse(false).label("invoice-worker · syncing 4 jobs"))
            .child(StatusDot::new(DotStatus::Error).label("rate-engine · health check failed"))
    });
    page.heading("StatusPill", Some("Keycap readouts: icon plus a mono caps LABEL · DETAIL."));
    page.demo("Statuses", |_, _| {
        row()
            .child(StatusPill::new(PillStatus::Ok, "Synced").detail("2 min ago"))
            .child(StatusPill::new(PillStatus::Syncing, "Syncing").animate(false))
            .child(StatusPill::new(PillStatus::Warning, "Slow network"))
    });
    page.demo("More statuses", |_, _| {
        row()
            .child(StatusPill::new(PillStatus::Error, "Build failed").detail("2 errors"))
            .child(StatusPill::new(PillStatus::Ai, "Apollo").detail("editing").animate(false))
            .child(StatusPill::new(PillStatus::Idle, "Idle"))
    });
}

fn chips(page: &mut Page) {
    page.heading("ResourceChip", Some("A coloured monogram plus a name; clickable chips hover, focus and press."));
    page.demo("Colors (clickable: hover them, Tab to focus)", |_, _| {
        let names = ["billing-api", "web-console", "rate-engine", "invoice-worker", "auth-gateway", "search-index"];
        row().gap(px(8.)).children(names.into_iter().zip(CatColor::ALL).map(|(name, cat)| {
            ResourceChip::new(SharedString::from(format!("chip-{name}")), name).color(cat).on_click(|_, _, _| {})
        }))
    });
    page.demo("Static states and monograms", |_, _| {
        let chip = |id: &'static str| ResourceChip::new(id, "billing-api").color(CatColor::Cat4).on_click(|_, _, _| {});
        row()
            .gap(px(8.))
            .child(chip("st-hover").state(ControlState::Hover))
            .child(chip("st-pressed").state(ControlState::Pressed))
            .child(chip("st-focused").state(ControlState::Focused))
            .child(ResourceChip::new("st-disabled", "legacy-api").color(CatColor::Cat3).on_click(|_, _, _| {}).disabled(true))
            .child(ResourceChip::new("mono-dp", "data pipeline").monogram("DP").color(CatColor::Cat1))
            .child(ResourceChip::new("mono-oc", "ops console").monogram("OC").color(CatColor::Cat6))
    });
}

fn metrics(page: &mut Page) {
    page.heading("Sparkline", Some("One path per line and area; the AI tone strokes the AI gradient."));
    page.demo("Tones", |_, _| {
        let spark = |data: &'static [f32], tone| Sparkline::new(data).tone(tone).animate(false);
        row()
            .gap(px(20.))
            .child(spark(&UP, Tone::Accent))
            .child(spark(&UP, Tone::Success))
            .child(spark(&SPIKY, Tone::Danger))
            .child(spark(&UP, Tone::Ai))
            .child(spark(&DOWN, Tone::Neutral))
    });
    page.demo("Line only, sizes, fill width", |_, _| {
        row()
            .gap(px(20.))
            .child(Sparkline::new(&DOWN[..]).tone(Tone::Success).area(false).animate(false))
            .child(Sparkline::new(&UP[..]).width(64.).height(16.).animate(false))
            .child(Sparkline::new(&UP[..]).tone(Tone::Ai).width(160.).height(40.).animate(false))
            .child(div().w(px(240.)).child(Sparkline::new(&UP[..]).fill_width().height(40.)))
    });
    page.heading("Stat", Some("Caps label, large value, change pill and trend, in cards."));
    page.row(|_, _| {
        div()
            .flex()
            .gap(px(16.))
            .w(px(720.))
            .child(stat_card("st-latency", Stat::new("p95 latency", "182").unit("ms").delta(-4.2).spark(&DOWN[..])))
            .child(stat_card("st-runs", Stat::new("Apollo runs", "512").delta(22.5).spark(&UP[..])))
            .child(stat_card(
                "st-errors",
                Stat::new("Error rate", "0.8").unit("%").delta(3.1).tone(Tone::Danger).spark(&SPIKY[..]),
            ))
    });
    page.row(|_, _| {
        div()
            .flex()
            .gap(px(16.))
            .w(px(720.))
            .child(stat_card("st-tests", Stat::new("Test runs", "1,284").delta(6.3).icon(IconName::Play)))
            .child(stat_card("st-branches", Stat::new("Open branches", "17").icon(IconName::GitBranch)))
            .child(stat_card("st-edits", Stat::new("Apollo edits", "96").tone(Tone::Ai).delta(9.8).icon(IconName::Sparkles)))
    });
}

fn stat_card(id: &'static str, stat: Stat) -> Card {
    Card::new(id).flex_1().min_w_0().child(stat)
}
