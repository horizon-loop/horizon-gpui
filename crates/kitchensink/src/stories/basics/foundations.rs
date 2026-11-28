//! Web preview stories `Kbd/*`, `Divider/*`, `Tray/*`, `Groove/*`, `Stack/*` and `Inline/*`
//! (`horizon-ui/.design-sync/previews/<Comp>.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{
    App, BoxShadow, Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled, Window, div, point, px,
};
use horizon_core::components::text::{exact_line, exact_line_with};
use horizon_core::prelude::*;

/// Web `{ padding: 16 }`.
fn pad() -> Div {
    div().p(px(16.))
}

/// The web `DarkTheme` stories paint their own canvas.
fn canvas_pad(cx: &App) -> Div {
    pad().size_full().bg(cx.theme().color.canvas)
}

/// A `text-hz-<step>` span in `color`.
fn span(text: &'static str, step: horizon_core::tokens::TextStep, color: Hsla) -> Div {
    div().text_size(px(step.size)).line_height(px(step.line_height)).text_color(color).child(text)
}

/// `text-hz-sm` span in `color`.
fn sm(text: &'static str, color: Hsla, cx: &App) -> Div {
    span(text, cx.theme().text.sm, color)
}

/// `font-hz-mono text-hz-<step> text-hz-<color>` span.
fn mono(text: &'static str, step: horizon_core::tokens::TextStep, color: Hsla, cx: &App) -> Div {
    span(text, step, color).font_family(cx.theme().font.mono.clone())
}

// ---------------------------------------------------------------------------------------------------------------
// Kbd

pub const KBD_SIZES: Story = Story {
    component: "Kbd",
    story: "Sizes",
    width: 140.,
    height: 58.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(inline(4).child(Kbd::new(["⌘", "K"])).child(Kbd::new(["⌘", "K"]).size(KbdSize::Md)))
        })
    },
};

pub const KBD_COMBINATIONS: Story = Story {
    component: "Kbd",
    story: "Combinations",
    width: 310.,
    height: 50.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(
                inline(3)
                    .flex_wrap()
                    .child(Kbd::new(["⇧", "⌘", "P"]))
                    .child(Kbd::new(["Ctrl", "Alt", "L"]))
                    .child(Kbd::new(["Esc"]))
                    .child(Kbd::new(["⌥", "↵"]))
                    .child(Kbd::new(["F5"])),
            )
        })
    },
};

pub const KBD_SHORTCUT_LIST: Story = Story {
    component: "Kbd",
    story: "ShortcutList",
    width: 300.,
    height: 128.,
    build: |_, _| {
        element_fn(|_, cx| {
            const ROWS: [(&str, &[&str]); 4] = [
                ("Command palette", &["⌘", "K"]),
                ("Run tests", &["⌃", "⇧", "R"]),
                ("Ask Apollo", &["⌘", "I"]),
                ("Go to file", &["⌘", "P"]),
            ];
            let fg = cx.theme().color.fg;
            pad().w(px(300.)).child(stack(2).children(ROWS.map(|(label, keys)| {
                inline(2).justify_between().child(sm(label, fg, cx)).child(Kbd::new(keys.iter().copied()))
            })))
        })
    },
};

pub const KBD_DARK_THEME: Story = Story {
    component: "Kbd",
    story: "DarkTheme",
    width: 246.,
    height: 58.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas_pad(cx).child(
                inline(3)
                    .flex_wrap()
                    .child(Kbd::new(["⌘", "K"]))
                    .child(Kbd::new(["⌘", "K"]).size(KbdSize::Md))
                    .child(Kbd::new(["⇧", "⌘", "P"]))
                    .child(Kbd::new(["Esc"])),
            )
        })
    },
};

// ---------------------------------------------------------------------------------------------------------------
// Divider

/// Web `{ padding: 16, width: 360 }`.
fn divider_pad() -> Div {
    pad().w(px(360.))
}

/// Web: `Inline gap={3} className="h-6"` of muted labels split by vertical dividers. Labels at their exact widths so
/// the dividers land where the web's do.
fn vertical_row(labels: &[&'static str], window: &mut Window, cx: &App) -> Div {
    let sm = cx.theme().text.sm;
    let muted = cx.theme().color.fg_muted;
    let mut row = inline(3).h(px(24.)).text_size(px(sm.size)).line_height(px(sm.line_height)).text_color(muted);
    for (i, label) in labels.iter().enumerate() {
        if i > 0 {
            row = row.child(Divider::vertical());
        }
        row = row.child(exact_line(SharedString::from(*label), sm.size, window));
    }
    row
}

pub const DIVIDER_HORIZONTAL: Story = Story {
    component: "Divider",
    story: "Horizontal",
    width: 360.,
    height: 89.,
    build: |_, _| {
        element_fn(|_, cx| {
            let c = &cx.theme().color;
            divider_pad().child(
                stack(3)
                    .child(sm("InvoiceService.kt", c.fg, cx))
                    .child(Divider::horizontal())
                    .child(sm("RateTable.kt", c.fg_muted, cx)),
            )
        })
    },
};

pub const DIVIDER_DASHED: Story = Story {
    component: "Divider",
    story: "Dashed",
    width: 360.,
    height: 89.,
    build: |_, _| {
        element_fn(|_, cx| {
            let c = &cx.theme().color;
            divider_pad().child(
                stack(3)
                    .child(sm("Staged · 3 files", c.fg, cx))
                    .child(Divider::horizontal().dashed())
                    .child(sm("Unstaged · 2 files", c.fg_muted, cx)),
            )
        })
    },
};

pub const DIVIDER_WITH_LABEL: Story = Story {
    component: "Divider",
    story: "WithLabel",
    width: 360.,
    height: 102.,
    build: |_, _| {
        element_fn(|_, cx| {
            let muted = cx.theme().color.fg_muted;
            divider_pad().child(
                stack(3)
                    .child(sm("Refactor RateTable lookup", muted, cx))
                    .child(Divider::horizontal().label("Today"))
                    .child(sm("Extract InvoiceService totals", muted, cx)),
            )
        })
    },
};

pub const DIVIDER_VERTICAL: Story = Story {
    component: "Divider",
    story: "Vertical",
    width: 360.,
    height: 56.,
    build: |_, _| {
        element_fn(|window, cx| divider_pad().child(vertical_row(&["Files", "Symbols", "Commits"], window, cx)))
    },
};

pub const DIVIDER_DARK_THEME: Story = Story {
    component: "Divider",
    story: "DarkTheme",
    width: 360.,
    height: 120.,
    build: |_, _| {
        element_fn(|window, cx| {
            canvas_pad(cx).w(px(360.)).child(
                stack(4)
                    .child(Divider::horizontal())
                    .child(Divider::horizontal().dashed())
                    .child(Divider::horizontal().label("Yesterday"))
                    .child(vertical_row(&["Files", "Symbols"], window, cx)),
            )
        })
    },
};

// ---------------------------------------------------------------------------------------------------------------
// Tray and Groove: the web `Key` (actions/Key.tsx) is a later wave's component, so the stories draw a stand-in.

#[derive(Clone, Copy, PartialEq)]
enum KeyTone {
    Default,
    Ai,
    Danger,
}

/// Stand-in for the web `Key`: `hz-key` keycap, `rounded-hz-key`, md `size-hz-key` with an 18px icon or sm
/// `size-hz-key-sm` with a 15px icon; tone colours the icon (`fg`, `ai-2`, `danger`); `pressed` swaps to the
/// `key-down` recipe sunk 1px; `live_ai` adds the `hz-live-dot-ai` dot at `right-1 top-1` (static: the web pulses
/// it, `hz-live` 2s).
fn keycap(icon: IconName, small: bool, tone: KeyTone, pressed: bool, live_ai: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.color;
    let (edge, icon_px) = if small { (theme.space.key_sm, 15.) } else { (theme.space.key, 18.) };
    let color = match tone {
        KeyTone::Default => c.fg,
        KeyTone::Ai => c.ai_2,
        KeyTone::Danger => c.danger,
    };
    let depth = if pressed { &theme.depth.key_down } else { &theme.depth.key };
    let dot = live_ai.then(|| {
        // `box-shadow: 0 0 0 2px <ai-2 25%>, 0 0 8px <ai-2 60%>`. GPUI does not grow a drop shadow's corner radius by
        // its spread (gpui `window.rs:4393-4399`), so the 2px ring is its own round layer over the glow.
        let glow = BoxShadow {
            color: c.ai_2.opacity(0.6),
            offset: point(px(0.), px(0.)),
            blur_radius: px(8.),
            spread_radius: px(0.),
            inset: false,
        };
        let at = |inset: f32, size: f32| {
            div().absolute().top(px(inset)).right(px(inset)).size(px(size)).rounded(px(size / 2.))
        };
        div()
            .absolute()
            .inset_0()
            .child(at(4., 7.).shadow(vec![glow]))
            .child(at(2., 11.).bg(c.ai_2.opacity(0.25)))
            .child(at(4., 7.).bg(c.ai_2))
    });
    Surface::on(div().flex().flex_none().items_center().justify_center().w(px(edge)), depth.clone(), theme.radius.key)
        .height(edge)
        .sunk(pressed)
        .child(Icon::new(icon).size(px(icon_px)).color(color))
        .children(dot)
}

fn key(icon: IconName, cx: &App) -> impl IntoElement {
    keycap(icon, false, KeyTone::Default, false, false, cx)
}

fn key_sm(icon: IconName, cx: &App) -> impl IntoElement {
    keycap(icon, true, KeyTone::Default, false, false, cx)
}

fn key_pressed(icon: IconName, cx: &App) -> impl IntoElement {
    keycap(icon, false, KeyTone::Default, true, false, cx)
}

/// Pill buttons in a pill tray: concentric (P3) without radius maths.
fn compact_tray() -> Tray {
    Tray::new().padding(TrayPadding::Sm).radius(TrayRadius::Full)
}

pub const TRAY_TOOLBAR_TRAY: Story = Story {
    component: "Tray",
    story: "ToolbarTray",
    width: 314.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().flex().child(
                Tray::new()
                    .child(key(IconName::PanelLeft, cx))
                    .child(key(IconName::Search, cx))
                    .child(Groove::vertical())
                    .child(key(IconName::Play, cx))
                    .child(key_pressed(IconName::Build, cx))
                    .child(Groove::vertical())
                    .child(Kbd::new(["⌘", "K"]).size(KbdSize::Md)),
            )
        })
    },
};

pub const TRAY_COMPACT: Story = Story {
    component: "Tray",
    story: "Compact",
    width: 160.,
    height: 74.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().flex().child(
                compact_tray()
                    .child(key_sm(IconName::Undo, cx))
                    .child(key_sm(IconName::Redo, cx))
                    .child(Groove::vertical())
                    .child(key_sm(IconName::Save, cx)),
            )
        })
    },
};

pub const TRAY_AI_TRAY: Story = Story {
    component: "Tray",
    story: "AiTray",
    width: 194.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().flex().child(
                Tray::new()
                    .child(keycap(IconName::Sparkles, false, KeyTone::Ai, false, true, cx))
                    .child(key(IconName::Context, cx))
                    .child(Groove::vertical())
                    .child(keycap(IconName::Stop, false, KeyTone::Danger, false, false, cx)),
            )
        })
    },
};

pub const TRAY_DARK_THEME: Story = Story {
    component: "Tray",
    story: "DarkTheme",
    width: 286.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas_pad(cx)
                .flex()
                .gap(px(12.))
                .items_center()
                .child(
                    Tray::new()
                        .child(key(IconName::Search, cx))
                        .child(Groove::vertical())
                        .child(key(IconName::Play, cx))
                        .child(key_pressed(IconName::Build, cx)),
                )
                .child(compact_tray().child(key_sm(IconName::Undo, cx)).child(key_sm(IconName::Redo, cx)))
        })
    },
};

pub const GROOVE_VERTICAL_IN_TRAY: Story = Story {
    component: "Groove",
    story: "VerticalInTray",
    width: 300.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().flex().child(
                Tray::new()
                    .child(key(IconName::PanelLeft, cx))
                    .child(key(IconName::Search, cx))
                    .child(Groove::vertical())
                    .child(key(IconName::Play, cx))
                    .child(key(IconName::Debug, cx))
                    .child(Groove::vertical())
                    .child(key(IconName::Settings, cx)),
            )
        })
    },
};

pub const GROOVE_SMALL_TRAY: Story = Story {
    component: "Groove",
    story: "SmallTray",
    width: 160.,
    height: 74.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().flex().child(
                compact_tray()
                    .child(key_sm(IconName::Undo, cx))
                    .child(key_sm(IconName::Redo, cx))
                    .child(Groove::vertical())
                    .child(key_sm(IconName::Copy, cx)),
            )
        })
    },
};

pub const GROOVE_HORIZONTAL: Story = Story {
    component: "Groove",
    story: "Horizontal",
    width: 320.,
    height: 90.,
    build: |_, _| {
        element_fn(|_, cx| {
            let c = &cx.theme().color;
            pad().w(px(320.)).child(
                stack(3)
                    .child(sm("Run configuration", c.fg, cx))
                    .child(Groove::horizontal())
                    .child(sm("InvoiceServiceTest · 42 tests", c.fg_muted, cx)),
            )
        })
    },
};

pub const GROOVE_DARK_THEME: Story = Story {
    component: "Groove",
    story: "DarkTheme",
    width: 266.,
    height: 88.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas_pad(cx).flex().child(
                Tray::new()
                    .child(key(IconName::Search, cx))
                    .child(Groove::vertical())
                    .child(key(IconName::Play, cx))
                    .child(key_pressed(IconName::Build, cx))
                    .child(Groove::vertical())
                    .child(Kbd::new(["⌘", "K"]).size(KbdSize::Md)),
            )
        })
    },
};

// ---------------------------------------------------------------------------------------------------------------
// Stack and Inline

/// Web chip: `bg-hz-inset rounded-hz-chip px-2 py-1 text-hz-sm text-hz-fg`.
fn chip(label: &'static str, window: &mut Window, cx: &App) -> Div {
    let theme = cx.theme();
    let sm = theme.text.sm;
    let (inset, fg, radius) = (theme.color.inset, theme.color.fg, theme.radius.chip);
    div()
        .bg(inset)
        .rounded(px(radius))
        .px(px(8.))
        .py(px(4.))
        .text_size(px(sm.size))
        .line_height(px(sm.line_height))
        .text_color(fg)
        .child(exact_line(SharedString::from(label), sm.size, window))
}

/// Web panel on `base`: `bg-hz-surface rounded-hz-field` with `box-shadow: inset 0 0 0 1px var(--color-hz-line)`.
fn line_box(base: Div, cx: &App) -> Div {
    let theme = cx.theme();
    base.bg(theme.color.surface).rounded(px(theme.radius.field)).shadow(vec![BoxShadow {
        color: theme.color.line,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: true,
    }])
}

/// `font-hz-mono text-hz-sm text-hz-fg` value at its exact width (right-aligned in a `justify-between` row).
fn mono_value(text: &'static str, window: &mut Window, cx: &App) -> Div {
    let theme = cx.theme();
    let sm = theme.text.sm;
    let family = theme.font.mono.clone();
    let fg = theme.color.fg;
    div()
        .text_size(px(sm.size))
        .line_height(px(sm.line_height))
        .text_color(fg)
        .child(exact_line_with(SharedString::from(text), sm.size, Some(family), None, window))
}

/// Web: `Stack gap={1}` of `text-hz-md font-medium text-hz-fg` "Build #1284" over `text-hz-xs text-hz-fg-subtle`.
fn build_heading(cx: &App) -> Div {
    let theme = cx.theme();
    stack(1)
        .child(span("Build #1284", theme.text.md, theme.color.fg).font_weight(FontWeight::MEDIUM))
        .child(span("Succeeded in 14s", theme.text.xs, theme.color.fg_subtle))
}

/// Web: `Inline gap={2} justify="between"`: a muted label and a mono value.
fn summary_row(label: &'static str, value: &'static str, window: &mut Window, cx: &App) -> Div {
    let muted = cx.theme().color.fg_muted;
    inline(2).justify_between().child(sm(label, muted, cx)).child(mono_value(value, window, cx))
}

pub const STACK_BUILD_SUMMARY: Story = Story {
    component: "Stack",
    story: "BuildSummary",
    width: 320.,
    height: 126.,
    build: |_, _| {
        element_fn(|window, cx| {
            pad().w(px(320.)).child(
                stack(3)
                    .child(build_heading(cx))
                    .child(summary_row("Branch", "feature/rate-table", window, cx))
                    .child(summary_row("Tests", "42 passed", window, cx)),
            )
        })
    },
};

pub const STACK_GAPS: Story = Story {
    component: "Stack",
    story: "Gaps",
    width: 379.,
    height: 190.,
    build: |_, _| {
        element_fn(|window, cx| {
            let theme = cx.theme();
            let (xs, subtle) = (theme.text.xs, theme.color.fg_subtle);
            pad().child(inline(6).items_start().children([(1, "gap 1"), (3, "gap 3"), (6, "gap 6")].map(
                |(gap, label)| {
                    stack(gap)
                        .child(mono(label, xs, subtle, cx))
                        .child(chip("InvoiceService", window, cx))
                        .child(chip("RateTable", window, cx))
                        .child(chip("TaxRule", window, cx))
                },
            )))
        })
    },
};

pub const STACK_ALIGNMENT: Story = Story {
    component: "Stack",
    story: "Alignment",
    width: 424.,
    height: 134.,
    build: |_, _| {
        element_fn(|window, cx| {
            let theme = cx.theme();
            let (xs, subtle) = (theme.text.xs, theme.color.fg_subtle);
            pad().child(inline(4).items_start().children(["start", "center", "end"].map(|align| {
                let column = stack(2);
                let column = match align {
                    "start" => column.items_start(),
                    "center" => column.items_center(),
                    _ => column.items_end(),
                };
                line_box(column, cx)
                    .w(px(120.))
                    .p(px(12.))
                    .child(mono(align, xs, subtle, cx))
                    .child(chip("main", window, cx))
                    .child(chip("+12 −4", window, cx))
            })))
        })
    },
};

pub const STACK_DARK_THEME: Story = Story {
    component: "Stack",
    story: "DarkTheme",
    width: 320.,
    height: 106.,
    build: |_, _| {
        element_fn(|window, cx| {
            canvas_pad(cx).w(px(320.)).child(
                stack(3)
                    .child(build_heading(cx))
                    .child(inline(2).child(chip("main", window, cx)).child(chip("+12 −4", window, cx))),
            )
        })
    },
};

/// Web `{ padding: 16, width: 340 }`.
fn inline_pad() -> Div {
    pad().w(px(340.))
}

pub const INLINE_CHIPS: Story = Story {
    component: "Inline",
    story: "Chips",
    width: 340.,
    height: 56.,
    build: |_, _| {
        element_fn(|window, cx| {
            inline_pad().child(
                inline(2)
                    .child(chip("main", window, cx))
                    .child(chip("+12 −4", window, cx))
                    .child(chip("3 files", window, cx)),
            )
        })
    },
};

pub const INLINE_JUSTIFY: Story = Story {
    component: "Inline",
    story: "Justify",
    width: 340.,
    height: 216.,
    build: |_, _| {
        element_fn(|window, cx| {
            let theme = cx.theme();
            let (xs, subtle) = (theme.text.xs, theme.color.fg_subtle);
            inline_pad().child(stack(2).children(["start", "center", "end", "between"].map(|justify| {
                let row = line_box(div(), cx).flex().flex_row().items_center().gap(px(8.)).p(px(8.));
                let row = match justify {
                    "start" => row.justify_start(),
                    "center" => row.justify_center(),
                    "end" => row.justify_end(),
                    _ => row.justify_between(),
                };
                row.child(mono(justify, xs, subtle, cx)).child(chip("Run", window, cx))
            })))
        })
    },
};

pub const INLINE_WRAP: Story = Story {
    component: "Inline",
    story: "Wrap",
    width: 260.,
    height: 120.,
    build: |_, _| {
        element_fn(|window, cx| {
            pad().w(px(260.)).child(
                inline(2).flex_wrap().children(
                    ["billing", "invoices", "rate-table", "tax", "refactor", "tests", "api", "ledger"]
                        .map(|label| chip(label, window, cx)),
                ),
            )
        })
    },
};

pub const INLINE_ICON_AND_LABEL: Story = Story {
    component: "Inline",
    story: "IconAndLabel",
    width: 340.,
    height: 96.,
    build: |_, _| {
        element_fn(|_, cx| {
            let c = &cx.theme().color;
            let row = |icon: IconName, label: &'static str, color: Hsla| {
                inline(2).child(Icon::new(icon).size(px(14.)).color(color)).child(sm(label, color, cx))
            };
            inline_pad().child(
                stack(2)
                    .child(row(IconName::GitBranch, "feature/rate-table", c.fg))
                    .child(row(IconName::Success, "42 tests passed", c.success))
                    .child(row(IconName::Clock, "Updated 2m ago", c.fg_muted)),
            )
        })
    },
};

pub const INLINE_DARK_THEME: Story = Story {
    component: "Inline",
    story: "DarkTheme",
    width: 340.,
    height: 84.,
    build: |_, _| {
        element_fn(|window, cx| {
            canvas_pad(cx).w(px(340.)).child(
                stack(3)
                    .child(inline(2).child(chip("main", window, cx)).child(chip("+12 −4", window, cx)))
                    .child(summary_row("Branch", "feature/rate-table", window, cx)),
            )
        })
    },
};
