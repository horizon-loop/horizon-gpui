//! Web preview stories `Card/*` (`horizon-ui/.design-sync/previews/Card.tsx`).
//!
//! `WithActionsAndFooter` and `StatCards` show the data components `Timeline` and `Stat` (with `DeltaPill` and
//! `Sparkline`) inside cards; those belong to the data category (a later wave), so the stories draw story-local
//! stand-ins with the same web classes. Only the Card is under test.

use crate::registry::{Story, element_fn};
use gpui::{
    App, Bounds, Div, FontWeight, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Styled, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::FluentBuilder, px,
};
use horizon_core::Size;
use horizon_core::prelude::*;

/// Web: `display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16; padding: 16`.
fn grid() -> Div {
    div().flex().gap(px(16.)).p(px(16.))
}

/// Web `BODY`: `<p className="text-hz-md text-hz-fg-muted">`.
fn body(cx: &App) -> Text {
    Text::new("All 42 checks passed. Ready to deploy.").size(TextSize::Md).color(cx.theme().color.fg_muted)
}

pub const ELEVATIONS: Story = Story {
    component: "Card",
    story: "Elevations",
    width: 940.,
    height: 132.,
    build: |_, _| {
        element_fn(|_, cx| {
            grid().children((0..3u8).map(|elevation| {
                Card::new(("elevation", elevation as usize))
                    .flex_1()
                    .min_w_0()
                    .elevation(elevation)
                    .title(format!("Elevation {elevation}"))
                    .description(if elevation == 0 { "Hairline ring only" } else { "Soft shadow" })
                    .child(body(cx))
            }))
        })
    },
};

pub const INTERACTIVE: Story = Story {
    component: "Card",
    story: "Interactive",
    width: 940.,
    height: 132.,
    build: |_, _| {
        element_fn(|_, cx| {
            let card = |id: &'static str, title: &'static str, description: &'static str| {
                Card::new(id).flex_1().min_w_0().interactive(true).title(title).description(description).child(body(cx))
            };
            grid()
                .child(card("billing", "billing-api", "Hover lifts one level"))
                .child(card("hovered", "Hovered", "Static hover look").state(ControlState::Hover))
                .child(card("legacy", "legacy-api", "Archived, not focusable").disabled(true))
        })
    },
};

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Done,
    Active,
    Pending,
}

/// Stand-in for the web `Timeline` (data/Timeline.tsx): 16px status nodes on a 1px rail, `text-hz-md font-medium`
/// titles, `pb-5` between items.
fn timeline(items: &[(&'static str, Step)], cx: &App) -> Div {
    let theme = cx.theme();
    let c = &theme.color;
    let md = theme.text.md;
    let last = items.len() - 1;
    div().relative().flex().flex_col().children(items.iter().enumerate().map(|(i, &(title, step))| {
        let node = div().relative().mt(px(2.)).size(px(16.)).flex_none().flex().items_center().justify_center().rounded_full();
        let node = match step {
            Step::Done => node.bg(c.success).child(Icon::new(IconName::Check).size(px(10.)).color(c.on_fill)),
            Step::Active => node.bg(c.accent),
            Step::Pending => node.bg(c.surface).border_1().border_color(c.line_strong),
        };
        div()
            .relative()
            .flex()
            .gap(px(12.))
            .when(i < last, |this| this.pb(px(20.)))
            .when(i < last, |this| this.child(div().absolute().left(px(7.5)).top(px(16.)).bottom_0().w(px(1.)).bg(c.line)))
            .child(node)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(md.size))
                    .line_height(px(md.line_height))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if step == Step::Pending { c.fg_muted } else { c.fg })
                    .child(title),
            )
    }))
}

pub const WITH_ACTIONS_AND_FOOTER: Story = Story {
    component: "Card",
    story: "WithActionsAndFooter",
    width: 258.,
    height: 256.,
    build: |_, _| {
        element_fn(|_, cx| {
            div().p(px(16.)).max_w(px(380.)).child(
                Card::new("deploy")
                    .title("Deploy billing-api")
                    .description("3 of 8 regions")
                    .actions(Button::new("details", "Details").size(Size::Sm).variant(ButtonVariant::Ghost))
                    .footer("Started 4m ago by Apollo")
                    .child(timeline(
                        &[("Build", Step::Done), ("Deploy eu-west", Step::Active), ("Smoke tests", Step::Pending)],
                        cx,
                    )),
            )
        })
    },
};

/// Stand-in for the web `DeltaPill` (no value): `h-5 rounded-full bg-hz-hover px-2 text-hz-xs`, a 12px arrow and the
/// percentage in the tone foreground.
fn delta_pill(delta: f32, tone: Option<Tone>, cx: &App) -> Div {
    let theme = cx.theme();
    let tone = tone.unwrap_or(if delta >= 0. { Tone::Success } else { Tone::Danger });
    let fg = tone.colors(theme).fg;
    let xs = theme.text.xs;
    div()
        .ml_auto()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .h(px(20.))
        .px(px(8.))
        .rounded_full()
        .bg(theme.color.hover)
        .text_size(px(xs.size))
        .line_height(px(xs.line_height))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(Icon::new(if delta >= 0. { IconName::ArrowUp } else { IconName::ArrowDown }).size(px(12.)))
        .child(format!("{:.1}%", delta.abs()))
}

/// Stand-in for the web fluid `Sparkline` (height 32, pad 3, 160 drawing width stretched): area fading from 28% to
/// clear, a 1.5px line, a 5px end dot. One canvas: two paths and a dot.
fn sparkline(data: &'static [f32], color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, _| {
            let (w, h) = (f32::from(bounds.size.width), 32.);
            let (min, max) = data.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            let span = if max > min { max - min } else { 1. };
            let step = (w - 6.) / (data.len() - 1) as f32;
            let o = bounds.origin;
            let pt = |i: usize, v: f32| point(o.x + px(3. + i as f32 * step), o.y + px(3. + (1. - (v - min) / span) * (h - 6.)));
            let mut area = PathBuilder::fill();
            let mut line = PathBuilder::stroke(px(1.5));
            for (i, &v) in data.iter().enumerate() {
                if i == 0 {
                    area.move_to(pt(i, v));
                    line.move_to(pt(i, v));
                } else {
                    area.line_to(pt(i, v));
                    line.line_to(pt(i, v));
                }
            }
            let last = pt(data.len() - 1, data[data.len() - 1]);
            area.line_to(point(last.x, o.y + px(h)));
            area.line_to(point(o.x + px(3.), o.y + px(h)));
            area.close();
            if let Ok(path) = area.build() {
                window.paint_path(
                    path,
                    linear_gradient(180., linear_color_stop(color.opacity(0.28), 0.), linear_color_stop(color.opacity(0.), 1.)),
                );
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, color);
            }
            let r = px(2.5);
            window.paint_quad(gpui::fill(Bounds::new(point(last.x - r, last.y - r), gpui::size(r * 2., r * 2.)), color).corner_radii(r));
        },
    )
    .w_full()
    .h(px(32.))
}

/// Stand-in for the web `Stat`: caps label (`hz-caps text-hz-xs text-hz-fg-subtle`), `text-hz-2xl font-semibold`
/// value, `text-hz-sm` unit, delta pill, optional sparkline; `flex flex-col gap-2`.
fn stat(label: &'static str, value: &'static str, unit: Option<&'static str>, delta: f32, tone: Option<Tone>, spark: Option<&'static [f32]>, cx: &App) -> Div {
    let theme = cx.theme();
    let c = &theme.color;
    let spark_color = tone.unwrap_or(if delta >= 0. { Tone::Success } else { Tone::Danger }).colors(theme).hue;
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(Text::new(label).size(TextSize::Xs).caps().tracking(0.12).color(c.fg_subtle))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .child(Text::new(value).size(TextSize::Xxl).weight(FontWeight::SEMIBOLD).color(c.fg))
                .children(unit.map(|unit| Text::new(unit).size(TextSize::Sm).color(c.fg_muted)))
                .child(delta_pill(delta, tone, cx)),
        )
        .children(spark.map(|data| sparkline(data, spark_color)))
}

const P95: &[f32] = &[22., 21., 23., 20., 19., 21., 18., 17., 18., 16., 15., 14.];

pub const STAT_CARDS: Story = Story {
    component: "Card",
    story: "StatCards",
    width: 688.,
    height: 174.,
    build: |_, _| {
        element_fn(|_, cx| {
            grid()
                .child(Card::new("p95").flex_1().min_w_0().padding(CardPadding::Lg).child(stat(
                    "p95 latency",
                    "182",
                    Some("ms"),
                    -4.2,
                    None,
                    Some(P95),
                    cx,
                )))
                .child(Card::new("requests").flex_1().min_w_0().child(stat("Requests", "1.2M", None, 12.4, None, None, cx)))
                .child(Card::new("errors").flex_1().min_w_0().padding(CardPadding::Sm).child(stat(
                    "Errors",
                    "37",
                    None,
                    -18.,
                    Some(Tone::Danger),
                    None,
                    cx,
                )))
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Card",
    story: "DarkTheme",
    width: 940.,
    height: 132.,
    build: |_, _| {
        element_fn(|_, cx| {
            grid()
                .bg(cx.theme().color.canvas)
                .child(Card::new("e1").flex_1().min_w_0().elevation(1).title("Elevation 1").description("Soft shadow").child(body(cx)))
                .child(
                    Card::new("billing")
                        .flex_1()
                        .min_w_0()
                        .interactive(true)
                        .title("billing-api")
                        .description("Hover lifts one level")
                        .actions(Button::new("details", "Details").size(Size::Sm).variant(ButtonVariant::Ghost))
                        .child(body(cx)),
                )
                .child(Card::new("requests").flex_1().min_w_0().child(stat("Requests", "1.2M", None, 12.4, None, None, cx)))
        })
    },
};
