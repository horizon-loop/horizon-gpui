//! Gallery section for `horizon-core` (cargo feature `basics`): every core component in its states. Owned by the
//! basics slice (CoreLook); see `crate::registry`. One page, one short row per demo (the page is a virtualized list).

use crate::registry::{Page, Section};
use gpui::{
    App, AppContext, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};
use horizon_core::Size;
use horizon_core::prelude::*;

pub const SECTIONS: &[Section] = &[Section { id: "basics", title: "Basics", build: basics }];

/// A wrapping row of demos.
fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(12.))
}

/// Icons per gallery row: 170 icons in 15 short rows.
const ICONS_PER_ROW: usize = 12;

fn basics(page: &mut Page, _window: &mut Window, cx: &mut App) {
    buttons(page, cx);
    checkboxes(page, cx);
    badges_and_tags(page);
    surfaces(page);
    layout(page);
    icons(page);
}

/// Loading buttons and spinners animate only while playing, so the page idles at 0 frames by default (an animation
/// on screen draws every frame by design).
struct Motion {
    playing: bool,
}

impl Render for Motion {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        let toggle = Button::new("motion-toggle", if playing { "Pause" } else { "Play animations" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.playing = !this.playing;
                cx.notify();
            }));
        let muted = cx.theme().color.fg_muted;
        let animated = playing.then(|| {
            row()
                .child(Button::new("load-primary", "Deploying").variant(ButtonVariant::Primary).loading(true))
                .child(Button::new("load-key", "Saving").loading(true))
                .child(Button::new("load-ai", "Thinking").variant(ButtonVariant::Ai).loading(true))
                .child(IconButton::new("load-icon", IconName::Settings).loading(true))
                .child(Spinner::new("sp-current").size(20.).color(muted))
                .child(Spinner::new("sp-accent").size(20.).tone(SpinnerTone::Accent))
                .child(Spinner::new("sp-ai").size(20.).tone(SpinnerTone::Ai))
                .children([12., 16., 24., 32.].map(|size| {
                    Spinner::new(SharedString::from(format!("sp-{size}"))).size(size).tone(SpinnerTone::Accent)
                }))
        });
        row().child(toggle).children(animated)
    }
}

fn buttons(page: &mut Page, cx: &mut App) {
    page.heading("Button", Some("Seven variants, three sizes; hover, press and Tab to see the live states."));
    page.demo("Variants", |_, _| {
        row().children(ButtonVariant::ALL.into_iter().map(|variant| {
            let label = format!("{variant:?}");
            let button = Button::new(SharedString::from(format!("variant-{label}")), label).variant(variant);
            if variant == ButtonVariant::Ai { button.leading(IconName::Sparkles) } else { button }
        }))
    });
    page.demo("Sizes", |_, _| {
        row().children([Size::Sm, Size::Md, Size::Lg].into_iter().flat_map(|size| {
            [ButtonVariant::Primary, ButtonVariant::Secondary].map(move |variant| {
                Button::new(SharedString::from(format!("size-{size:?}-{variant:?}")), format!("{size:?}"))
                    .variant(variant)
                    .size(size)
            })
        }))
    });
    page.demo("Static states", |_, _| {
        let key = |id: &'static str, label: &'static str| Button::new(id, label);
        row()
            .child(key("st-hover", "Hover").state(ControlState::Hover))
            .child(key("st-pressed", "Pressed").state(ControlState::Pressed))
            .child(key("st-focused", "Focused").state(ControlState::Focused))
            .child(key("st-selected", "Selected").selected(true))
            .child(key("st-disabled", "Disabled").disabled(true))
            .child(Button::new("st-primary-disabled", "Disabled").variant(ButtonVariant::Primary).disabled(true))
    });
    let motion = cx.new(|_| Motion { playing: false });
    page.demo("Loading and Spinner (isolated animated views; nothing draws while paused)", move |_, _| motion.clone());
    page.demo("Icons and shortcuts", |_, _| {
        row()
            .child(Button::new("ic-run", "Run").variant(ButtonVariant::Primary).leading(IconName::Play))
            .child(Button::new("ic-new", "New file").leading(IconName::Plus))
            .child(Button::new("ic-search", "Search").variant(ButtonVariant::Ghost).trailing_element(Kbd::new(["⌘", "K"])))
            .child(Button::new("ic-continue", "Continue").variant(ButtonVariant::Accent).trailing(IconName::ArrowRight))
    });
    page.demo("Full width", |_, _| {
        div().w(px(360.)).child(Button::new("full", "Create workspace").variant(ButtonVariant::Primary).full_width(true))
    });
    page.heading("IconButton", Some("Ghost by default; secondary keycap and AI variants; selected looks."));
    page.demo("Variants and states", |_, _| {
        let icon = |id: &'static str, icon: IconName| IconButton::new(id, icon).label(id);
        row()
            .child(icon("settings", IconName::Settings))
            .child(icon("run", IconName::Play).variant(ButtonVariant::Secondary))
            .child(icon("ask", IconName::Sparkles).variant(ButtonVariant::Ai))
            .child(icon("filter", IconName::Filter).selected(true))
            .child(icon("filter-key", IconName::Filter).variant(ButtonVariant::Secondary).selected(true))
            .child(icon("ask-on", IconName::Sparkles).variant(ButtonVariant::Ai).selected(true))
            .child(icon("disabled", IconName::Settings).disabled(true))
    });
    page.demo("Sizes", |_, _| {
        row().children([Size::Sm, Size::Md, Size::Lg].map(|size| {
            IconButton::new(SharedString::from(format!("refresh-{size:?}")), IconName::Refresh)
                .variant(ButtonVariant::Secondary)
                .size(size)
        }))
    });
}

/// Controlled checkboxes: the demo owns the values, the checkboxes report requested changes.
struct Checks {
    values: [CheckedState; 3],
}

impl Render for Checks {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const LABELS: [&str; 3] = ["Optimize imports on the fly", "Format on save", "Select all modules"];
        row().gap(px(24.)).items_start().children(LABELS.into_iter().enumerate().map(|(i, label)| {
            Checkbox::new(("check", i))
                .checked(self.values[i])
                .label(label)
                .on_change(cx.listener(move |this, next: &CheckedState, _, cx| {
                    this.values[i] = *next;
                    cx.notify();
                }))
        }))
    }
}

fn checkboxes(page: &mut Page, cx: &mut App) {
    page.heading("Checkbox", Some("Controlled: the owner keeps the value; Space or Enter toggles when focused."));
    let checks = cx.new(|_| Checks {
        values: [CheckedState::Unchecked, CheckedState::Checked, CheckedState::Indeterminate],
    });
    page.demo("Live", move |_, _| checks.clone());
    page.demo("Static states", |_, _| {
        row()
            .gap(px(24.))
            .child(Checkbox::new("cb-hover").label("Hover").state(ControlState::Hover))
            .child(Checkbox::new("cb-focused").label("Focused").checked(true).state(ControlState::Focused))
            .child(Checkbox::new("cb-pressed").label("Pressed").state(ControlState::Pressed))
            .child(Checkbox::new("cb-disabled").label("Disabled").disabled(true))
            .child(Checkbox::new("cb-disabled-on").label("Disabled checked").checked(true).disabled(true))
    });
    page.demo("With description", |_, _| {
        Checkbox::new("cb-desc").checked(true).label("Format on save").description("Runs the formatter before every commit")
    });
}

fn badges_and_tags(page: &mut Page) {
    page.heading("Badge", Some("Seven tones in soft, solid and outline; two sizes."));
    for variant in [BadgeVariant::Soft, BadgeVariant::Solid, BadgeVariant::Outline] {
        page.demo(format!("{variant:?}"), move |_, _| {
            row().gap(px(8.)).children(Tone::ALL.map(|tone| Badge::new(format!("{tone:?}")).tone(tone).variant(variant)))
        });
    }
    page.demo("Small with icon", |_, _| {
        row()
            .gap(px(8.))
            .child(Badge::new("Passed").tone(Tone::Success).size(BadgeSize::Sm).icon(IconName::Check))
            .child(Badge::new("2 failing").tone(Tone::Danger).size(BadgeSize::Sm).icon(IconName::Circle))
            .child(Badge::new("Apollo").tone(Tone::Ai).size(BadgeSize::Sm).icon(IconName::Sparkles))
            .child(Badge::new("v0.1.0").tone(Tone::Neutral).size(BadgeSize::Sm))
    });
    page.heading("Tag", Some("Neutral chips with a categorical dot, an icon or a remove button."));
    page.demo("Categories", |_, _| {
        row().gap(px(8.)).children(CatColor::ALL.into_iter().enumerate().map(|(i, cat)| Tag::new(format!("cat-{}", i + 1)).cat(cat)))
    });
    page.demo("Icons and remove", |_, _| {
        row()
            .gap(px(8.))
            .child(Tag::new("release/2.4").icon(IconName::GitBranch))
            .child(Tag::new("Apollo").icon(IconName::Bot))
            .child(Tag::new("infra").on_remove(|_, _, _| {}))
            .child(Tag::new("billing-api").cat(CatColor::Cat4).on_remove(|_, _, _| {}))
    });
    page.heading("Kbd", Some("Shortcuts as keycaps."));
    page.demo("Sizes and combinations", |_, _| {
        row()
            .child(Kbd::new(["⌘", "K"]))
            .child(Kbd::new(["⌘", "K"]).size(KbdSize::Md))
            .child(Kbd::new(["⇧", "⌘", "P"]))
            .child(Kbd::new(["Ctrl", "Alt", "L"]))
            .child(Kbd::new(["Esc"]))
    });
}

fn surfaces(page: &mut Page) {
    page.heading("Card", Some("Elevation 0..4; interactive cards lift one level on hover (nothing moves)."));
    page.demo("Elevations", |_, cx| {
        let muted = cx.theme().color.fg_muted;
        row().gap(px(16.)).children((0..5u8).map(|e| {
            Card::new(("card-elevation", e as usize))
                .w(px(150.))
                .elevation(e)
                .title(format!("Elevation {e}"))
                .child(Text::new("Ready to deploy.").size(TextSize::Sm).color(muted))
        }))
    });
    page.demo("Interactive", |_, cx| {
        let muted = cx.theme().color.fg_muted;
        let body = move || Text::new("All 42 checks passed.").size(TextSize::Sm).color(muted);
        row()
            .gap(px(16.))
            .child(Card::new("card-live").w(px(220.)).interactive(true).title("billing-api").child(body()).on_click(|_, _, _| {}))
            .child(Card::new("card-hover").w(px(220.)).interactive(true).title("Hovered").state(ControlState::Hover).child(body()))
            .child(Card::new("card-off").w(px(220.)).interactive(true).disabled(true).title("legacy-api").child(body()))
    });
    page.heading("Tray, Groove, Divider", Some("Raised tray with keycaps; engraved grooves; hairlines."));
    page.demo("Tray", |_, cx| {
        let key = cx.theme().depth.key.clone();
        let key_down = cx.theme().depth.key_down.clone();
        let radius = cx.theme().radius.key;
        let cap = |depth: &horizon_core::depth::Depth, icon: IconName| {
            Surface::on(div().flex().items_center().justify_center().size(px(40.)), depth.clone(), radius)
                .child(Icon::new(icon).size(px(18.)))
        };
        row()
            .child(
                Tray::new()
                    .child(cap(&key, IconName::PanelLeft))
                    .child(cap(&key, IconName::Search))
                    .child(Groove::vertical())
                    .child(cap(&key, IconName::Play))
                    .child(cap(&key_down, IconName::Build))
                    .child(Groove::vertical())
                    .child(Kbd::new(["⌘", "K"]).size(KbdSize::Md)),
            )
            .child(Tray::new().padding(TrayPadding::Sm).radius(TrayRadius::Key).child(Button::new("tray-undo", "Undo")).child(Groove::vertical()).child(Button::new("tray-save", "Save").variant(ButtonVariant::Primary)))
    });
    page.demo("Dividers", |_, cx| {
        let muted = cx.theme().color.fg_muted;
        let label = move |text: &'static str| Text::new(text).size(TextSize::Sm).color(muted);
        div()
            .w(px(360.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(Divider::horizontal())
            .child(Divider::horizontal().dashed())
            .child(Divider::horizontal().label("Today"))
            .child(Groove::horizontal())
            .child(inline(3).h(px(24.)).child(label("Files")).child(Divider::vertical()).child(label("Symbols")))
    });
    page.heading("Surface depths", Some("Every tactile recipe painted by one Surface element."));
    page.demo("Recipes", |_, cx| {
        let theme = cx.theme();
        let d = &theme.depth;
        let swatch = |depth: &horizon_core::depth::Depth, name: &'static str, fg| {
            Surface::on(div().flex().items_center().justify_center().w(px(96.)).text_color(fg), depth.clone(), theme.radius.key)
                .height(40.)
                .child(Text::new(name).size(TextSize::Sm))
        };
        let c = &theme.color;
        row()
            .gap(px(16.))
            .child(swatch(&d.key, "key", c.fg))
            .child(swatch(&d.key_down, "keyDown", c.fg))
            .child(swatch(&d.tray, "tray", c.fg))
            .child(swatch(&d.well, "well", c.fg))
            .child(swatch(&d.ink, "ink", c.on_ink))
            .child(swatch(&d.accent, "accent", c.fg_on_accent))
            .child(swatch(&d.danger, "danger", c.fg_on_accent))
            .child(swatch(&d.ai, "ai", c.fg_on_accent))
    });
}

fn layout(page: &mut Page) {
    page.heading("Stack and Inline", Some("`stack(gap)` columns and `inline(gap)` rows: plain divs on the web gap scale."));
    page.demo("Gaps", |_, cx| {
        let c = &cx.theme().color;
        let (inset, fg, subtle) = (c.inset, c.fg, c.fg_subtle);
        let chip = move |text: &'static str| {
            div().px(px(8.)).py(px(4.)).rounded(px(6.)).bg(inset).text_color(fg).child(Text::new(text).size(TextSize::Sm))
        };
        inline(6).items_start().children([1u8, 3, 6].map(|gap| {
            stack(gap)
                .child(Text::new(format!("gap {gap}")).size(TextSize::Xs).mono().color(subtle))
                .child(chip("InvoiceService"))
                .child(chip("RateTable"))
        }))
    });
    page.demo("Highlight", |_, _| Highlight::new("InvoiceService.kt", [0..2, 7..9]));
    page.heading("ScrollArea and SplitPane", Some("Overlay thumb on hover; drag the divider or focus it and use the arrows."));
    page.demo("ScrollArea (max height 140)", |_, cx| {
        let theme = cx.theme();
        let (step, muted) = (theme.text.sm, theme.color.fg_muted);
        let mono = theme.font.mono.clone();
        ScrollArea::new("demo-scroll").w(px(320.)).rounded(px(theme.radius.field)).bg(theme.color.inset).max_height(140.).child(
            div().p(px(12.)).children((1..=24).map(move |i| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .py(px(2.))
                    .child(FileIcon::new(FileKind::Kotlin).size(14.))
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(step.size))
                            .line_height(px(step.line_height))
                            .text_color(muted)
                            .child(format!("billing/Module{i:02}.kt")),
                    )
            })),
        )
    });
    page.demo("SplitPane", |_, cx| {
        let line = cx.theme().color.line;
        div()
            .w(px(472.))
            .h(px(160.))
            .rounded(px(10.))
            .shadow(vec![gpui::BoxShadow {
                color: line,
                offset: gpui::point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: true,
            }])
            .child(SplitPane::new("demo-split").default_size(180.).first("Explorer").second("Editor"))
    });
}

const FILE_KINDS: [FileKind; 32] = [
    FileKind::Folder, FileKind::FolderOpen, FileKind::Module, FileKind::SourceFolder, FileKind::TestFolder,
    FileKind::Resources, FileKind::Ts, FileKind::Tsx, FileKind::Js, FileKind::Jsx, FileKind::Json, FileKind::Css,
    FileKind::Html, FileKind::Md, FileKind::Kotlin, FileKind::Java, FileKind::Go, FileKind::Rust, FileKind::Python,
    FileKind::Swift, FileKind::Yaml, FileKind::Toml, FileKind::Xml, FileKind::Sql, FileKind::Shell, FileKind::Docker,
    FileKind::Git, FileKind::Lock, FileKind::Image, FileKind::Env, FileKind::Config, FileKind::File,
];

fn icons(page: &mut Page) {
    page.heading("FileIcon", Some("Tinted glyphs for structural kinds, monogram badges for languages."));
    for chunk in FILE_KINDS.chunks(ICONS_PER_ROW) {
        page.row(move |_, cx| {
            let subtle = cx.theme().color.fg_subtle;
            row().gap(px(4.)).children(chunk.iter().map(move |kind| {
                div()
                    .w(px(88.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .py(px(6.))
                    .child(FileIcon::new(*kind))
                    .child(Text::new(kind.name()).size(TextSize::Xs).color(subtle).truncate())
            }))
        });
    }
    page.heading("Icons", Some("The full web icon set (lucide, stroke 1.6), under the web names."));
    for chunk in IconName::ALL.chunks(ICONS_PER_ROW) {
        page.row(move |_, cx| icon_row(chunk, cx));
    }
}

fn icon_row(icons: &'static [IconName], cx: &App) -> Div {
    let c = &cx.theme().color;
    let (fg, subtle) = (c.fg, c.fg_subtle);
    row().gap(px(4.)).children(icons.iter().map(move |icon| {
        div()
            .w(px(88.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .py(px(6.))
            .child(Icon::new(*icon).size(px(18.)).color(fg))
            .child(Text::new(icon.name()).size(TextSize::Xs).color(subtle).truncate())
    }))
}
