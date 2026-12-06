//! The app's own `Foundations` group: the theme tokens every component paints with (colour palette, type scale,
//! depth recipes, radii and control sizes). Always compiled in, so the gallery has pages before any category
//! registers its sections.

use crate::registry::{Page, Section};
use gpui::{App, FontWeight, Hsla, IntoElement, ParentElement, Styled, Window, div, px};
use horizon_core::depth::Depth;
use horizon_core::prelude::*;
use horizon_core::tokens::Palette;

pub const SECTIONS: &[Section] = &[
    Section { id: "colors", title: "Colors", build: colors },
    Section { id: "type", title: "Type", build: type_scale },
    Section { id: "depth", title: "Depth", build: depth },
    Section { id: "sizes", title: "Radius and sizes", build: sizes },
];

/// Depth recipes (`cx.theme().depth`), painted with `surface(depth, radius)`.
const RECIPES: &[(&str, fn(&Theme) -> Depth)] = &[
    ("elevation[0]", |t| t.depth.elevation[0].clone()),
    ("elevation[1]", |t| t.depth.elevation[1].clone()),
    ("elevation[2]", |t| t.depth.elevation[2].clone()),
    ("elevation[3]", |t| t.depth.elevation[3].clone()),
    ("elevation[4]", |t| t.depth.elevation[4].clone()),
    ("key", |t| t.depth.key.clone()),
    ("key_down", |t| t.depth.key_down.clone()),
    ("tray", |t| t.depth.tray.clone()),
    ("well", |t| t.depth.well.clone()),
    ("ink", |t| t.depth.ink.clone()),
    ("accent", |t| t.depth.accent.clone()),
    ("danger", |t| t.depth.danger.clone()),
    ("ai", |t| t.depth.ai.clone()),
];

fn depth(page: &mut Page, _window: &mut Window, _cx: &mut App) {
    page.note("Every tactile recipe of cx.theme().depth, painted by one surface(depth, radius) element each (ring, lit and bottom edges, face, drops as box shadows).");
    page.heading("Elevations", Some("Cards and floating panels: elevation[0..=4] (shadow-hz-0..4)."));
    page.row(|_, cx| recipe_row(&RECIPES[..5], cx));
    page.heading("Controls", Some("Keycaps, trays, wells and filled controls."));
    page.row(|_, cx| recipe_row(&RECIPES[5..9], cx));
    page.row(|_, cx| recipe_row(&RECIPES[9..], cx));
}

fn recipe_row(recipes: &'static [(&'static str, fn(&Theme) -> Depth)], cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    div().flex().gap(px(20.)).py(px(8.)).children(recipes.iter().map(|(name, recipe)| {
        let filled = matches!(*name, "ink" | "accent" | "danger" | "ai");
        let color = match *name {
            "ink" => theme.color.on_ink,
            _ if filled => theme.color.fg_on_accent,
            _ => theme.color.fg_muted,
        };
        surface(recipe(theme), theme.radius.card)
            .flex_1()
            .min_w_0()
            .h(px(72.))
            .flex()
            .items_center()
            .justify_center()
            .child(Text::new(*name).size(TextSize::Sm).mono().color(color))
    }))
}

fn sizes(page: &mut Page, _window: &mut Window, _cx: &mut App) {
    page.note("Corner radii (cx.theme().radius) and control heights for the active density and scale (cx.theme().space).");
    page.heading("Radius", None);
    page.row(|_, cx| {
        let theme = cx.theme();
        let r = &theme.radius;
        div().flex().gap(px(16.)).children(
            [("chip", r.chip), ("control", r.control), ("field", r.field), ("key", r.key), ("card", r.card), ("tray", r.tray), ("window", r.window)]
                .map(|(name, radius)| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(div().h(px(64.)).rounded(px(radius)).bg(theme.color.surface).border_1().border_color(theme.color.line_strong))
                        .child(Text::new(format!("{name} {radius}")).size(TextSize::Xs).mono().color(theme.color.fg_subtle))
                }),
        )
    });
    page.heading("Control heights", None);
    page.row(|_, cx| {
        let theme = cx.theme();
        let s = &theme.space;
        div().flex().items_end().gap(px(16.)).children(
            [
                ("control_sm", s.control_sm),
                ("control_md", s.control_md),
                ("control_lg", s.control_lg),
                ("field", s.field),
                ("field_lg", s.field_lg),
                ("key_sm", s.key_sm),
                ("key", s.key),
            ]
            .map(|(name, height)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(div().h(px(height)).rounded(px(theme.radius.control)).bg(theme.color.accent_tint))
                    .child(Text::new(format!("{name} {height}")).size(TextSize::Xs).mono().color(theme.color.fg_subtle))
            }),
        )
    });
    page.heading("Row heights", None);
    page.row(|_, cx| {
        let theme = cx.theme();
        let s = &theme.space;
        div().flex().items_end().gap(px(16.)).children([("row", s.row), ("list_row", s.list_row), ("palette_row", s.palette_row)].map(
            |(name, height)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(div().h(px(height)).rounded(px(theme.radius.control)).bg(theme.color.hover_2))
                    .child(Text::new(format!("{name} {height}")).size(TextSize::Xs).mono().color(theme.color.fg_subtle))
            },
        ))
    });
}

/// Swatches per row: short rows keep the page cheap to scroll.
const SWATCHES_PER_ROW: usize = 4;

/// Palette groups by token-name prefix, in palette order.
const GROUPS: &[(&str, &str, &[&str])] = &[
    ("Surfaces", "Page, panel and floating fills.", &["canvas", "panel", "surface", "raised", "overlay", "dialog", "inset", "field"]),
    ("Text", "Foreground ramp and text on fills.", &["fg", "fg-", "ink", "on-"]),
    ("Lines and states", "Hairlines, hover / press / selection washes, focus.", &["line", "hover", "pressed", "selected", "focus-ring", "caret-row", "selection-text", "scrim"]),
    ("Keys and wells", "The tactile depth recipes' edge and face colours.", &["key-", "tray-", "well", "live"]),
    ("Accent and status", "", &["accent", "success", "warning", "danger", "info"]),
    ("Categories", "Tag and chart category hues.", &["cat-"]),
    ("Syntax", "Code highlighting.", &["syn-"]),
    ("AI and VCS", "", &["ai-", "vcs-"]),
    ("Tooltip", "", &["tooltip"]),
];

fn group_of(name: &str) -> usize {
    GROUPS
        .iter()
        .position(|(_, _, prefixes)| {
            prefixes.iter().any(|prefix| if prefix.ends_with('-') { name.starts_with(prefix) } else { name == *prefix || name.starts_with(&format!("{prefix}-")) })
        })
        .unwrap_or(GROUPS.len() - 1)
}

fn colors(page: &mut Page, _window: &mut Window, _cx: &mut App) {
    page.note("Every colour token of the active theme, as cx.theme().color.<token> (snake_case). Switch the theme in the title bar to compare.");
    for (index, (title, description, _)) in GROUPS.iter().enumerate() {
        let names: Vec<&'static str> =
            Palette::<Hsla>::NAMES.iter().copied().filter(|name| group_of(name) == index).collect();
        if names.is_empty() {
            continue;
        }
        page.heading(*title, (!description.is_empty()).then_some(*description));
        for chunk in names.chunks(SWATCHES_PER_ROW) {
            let chunk = chunk.to_vec();
            page.row(move |_, cx| {
                div().flex().gap(px(12.)).children(chunk.iter().map(|name| swatch(name, cx)))
            });
        }
    }
}

fn swatch(name: &'static str, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let fill = theme.color.get(name).unwrap_or_default();
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .size(px(36.))
                .flex_none()
                .rounded(px(theme.radius.control))
                .bg(fill)
                .border_1()
                .border_color(theme.color.line),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(Text::new(name).size(TextSize::Sm).weight(FontWeight::MEDIUM).truncate())
                .child(Text::new(hex(fill)).size(TextSize::Xs).mono().color(theme.color.fg_subtle)),
        )
}

fn hex(color: Hsla) -> String {
    let rgba = color.to_rgb();
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    if rgba.a >= 0.999 {
        format!("#{:02x}{:02x}{:02x}", byte(rgba.r), byte(rgba.g), byte(rgba.b))
    } else {
        format!("#{:02x}{:02x}{:02x} {:.0}%", byte(rgba.r), byte(rgba.g), byte(rgba.b), rgba.a * 100.)
    }
}

const SIZES: &[(TextSize, &str)] = &[
    (TextSize::Xxl, "2xl"),
    (TextSize::Xl, "xl"),
    (TextSize::Lg, "lg"),
    (TextSize::Md, "md"),
    (TextSize::Base, "base"),
    (TextSize::Sm, "sm"),
    (TextSize::Xs, "xs"),
];

const SAMPLE: &str = "Ship the release when all 42 checks pass";

fn type_scale(page: &mut Page, _window: &mut Window, _cx: &mut App) {
    page.note("The type scale (Text::size) in bundled static Inter, and JetBrains Mono for code.");
    page.heading("Sans", None);
    for &(size, label) in SIZES {
        page.row(move |_, cx| sample_row(size, label, false, cx));
    }
    page.heading("Weights", Some("Regular, medium, semibold and bold at md."));
    for (weight, label) in
        [(FontWeight::NORMAL, "400"), (FontWeight::MEDIUM, "500"), (FontWeight::SEMIBOLD, "600"), (FontWeight::BOLD, "700")]
    {
        page.demo(label, move |_, _| Text::new(SAMPLE).size(TextSize::Md).weight(weight));
    }
    page.heading("Mono", None);
    for &(size, label) in &SIZES[3..] {
        page.row(move |_, cx| sample_row(size, label, true, cx));
    }
    page.heading("Muted ramp", Some("fg, fg-muted, fg-subtle, fg-disabled."));
    page.row(|_, cx| {
        let c = &cx.theme().color;
        div().flex().flex_col().gap(px(4.)).children(
            [(c.fg, "fg"), (c.fg_muted, "fg-muted"), (c.fg_subtle, "fg-subtle"), (c.fg_disabled, "fg-disabled")]
                .map(|(color, name)| Text::new(format!("{name}: {SAMPLE}")).size(TextSize::Md).color(color)),
        )
    });
}

fn sample_row(size: TextSize, label: &'static str, mono: bool, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let step = size.step(&theme.text);
    let text = Text::new(SAMPLE).size(size);
    div()
        .flex()
        .items_baseline()
        .gap(px(16.))
        .child(
            div()
                .w(px(88.))
                .flex_none()
                .child(Text::new(format!("{label} {}/{}", step.size, step.line_height)).size(TextSize::Xs).mono().color(theme.color.fg_subtle)),
        )
        .child(div().min_w_0().child(if mono { text.mono() } else { text }.truncate()))
}
