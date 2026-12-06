//! `CodeBlock` (web `ai/CodeBlock.tsx`): a fenced code surface, a panel header with the file, the language and
//! Copy / Apply / Insert over a syntax-coloured body.
//!
//! Web: root `flex min-w-0 flex-col overflow-hidden rounded-hz-card bg-hz-inset text-hz-fg`; header `h-8 gap-2
//! bg-hz-panel pl-3 pr-1.5` (file icon, `text-hz-sm font-medium` name, `hz-caps text-hz-xs` language, Applied badge,
//! ghost `sm` Copy, ghost Insert, `ai` Apply); body `<pre>` `overflow-auto py-2.5 font-hz-mono text-hz-sm leading-5`,
//! each line `px-3` (`pl-0` after a `w-9 pr-3 text-right text-hz-xs text-hz-fg-subtle` line number), diff lines on
//! `success-tint` / `danger-tint`.
//!
//! Performance: the body is ONE text from the content cache (`horizon_text::styled_code`, keyed by code, language,
//! font and theme colours), so re-rendering a finished block costs a hash and a compare; unwrapped it is a
//! `horizon_text::CodeText`, whose shaping is kept app-wide (reopening a chat does not shape it again). Line numbers
//! are one more text (numbers joined by `\n`), diff fills one quad per changed line. Only `wrap` with line numbers or
//! diff fills lays out one row per line (each row must wrap on its own).

use horizon_core::sp;
use crate::look::tabular;
use gpui::{
    AnyElement, App, ClickEvent, ClipboardItem, ElementId, FontWeight, Hsla, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, StyleRefinement, Styled, StyledText, Window, div, font, prelude::*, px,
};
use horizon_core::components::text::web_text;
use horizon_core::components::{
    Badge, BadgeSize, Button, ButtonVariant, FileIcon, Icon, IconName, Text, TextSize, file_kind_from_name,
};
use horizon_core::{ActiveTheme, Size, Tone};
use horizon_text::{
    CodeText, DiffKind, HighlightedLine, Language, code_runs, diff_background, highlighted, styled_code,
};
use std::sync::Arc;
use std::time::Duration;

/// Web `variant`: `diff` colours added and removed lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CodeVariant {
    #[default]
    Code,
    Diff,
}

type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type CopyHandler = Box<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

/// How long the Copy button reads "Copied" (web 1.5 s).
const COPIED_FOR: Duration = Duration::from_millis(1500);
/// Body line height (web `leading-5`).
const LINE_H: f32 = 20.;
/// Body vertical padding (web `py-2.5`).
const PAD_Y: f32 = 10.;
/// Line-number gutter (web `w-9`).
const GUTTER_W: f32 = 36.;

#[derive(IntoElement)]
pub struct CodeBlock {
    id: ElementId,
    code: SharedString,
    lines: Option<Arc<[HighlightedLine]>>,
    language: Option<Language>,
    filename: Option<SharedString>,
    variant: CodeVariant,
    show_line_numbers: bool,
    max_height: Option<Pixels>,
    wrap: bool,
    applied: bool,
    label: Option<SharedString>,
    live: bool,
    on_copy: Option<CopyHandler>,
    on_apply: Option<Handler>,
    on_insert: Option<Handler>,
    style: StyleRefinement,
}

impl CodeBlock {
    /// `id` must be unique among siblings (it keys the Copy button's "Copied" state and the body's scroll offset).
    pub fn new(id: impl Into<ElementId>, code: impl Into<SharedString>) -> Self {
        CodeBlock {
            id: id.into(),
            code: code.into(),
            lines: None,
            language: None,
            filename: None,
            variant: CodeVariant::Code,
            show_line_numbers: false,
            max_height: None,
            wrap: false,
            applied: false,
            label: None,
            live: false,
            on_copy: None,
            on_apply: None,
            on_insert: None,
            style: StyleRefinement::default(),
        }
    }

    /// Default: `Diff` for the diff variant, else `Plain`.
    pub fn language(mut self, language: Language) -> Self {
        self.language = Some(language);
        self
    }

    pub fn filename(mut self, filename: impl Into<SharedString>) -> Self {
        self.filename = Some(filename.into());
        self
    }

    /// Pre-tokenized lines; they win over the code's own highlighting (the code is still what Copy writes).
    pub fn lines(mut self, lines: Arc<[HighlightedLine]>) -> Self {
        self.lines = Some(lines);
        self
    }

    pub fn variant(mut self, variant: CodeVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn show_line_numbers(mut self, show: bool) -> Self {
        self.show_line_numbers = show;
        self
    }

    /// The body scrolls past this height.
    pub fn max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.max_height = Some(height.into());
        self
    }

    /// Wrap long lines instead of scrolling horizontally.
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Swaps Apply for an "Applied" badge.
    pub fn applied(mut self, applied: bool) -> Self {
        self.applied = applied;
        self
    }

    /// The code is still arriving (a streaming fence): highlight it directly instead of through the content cache,
    /// which would fill with every prefix.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    /// Accessible name of the scrollable code region. Default: "<file> source" or "Code".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Called with the code when Copy is pressed, before the clipboard write.
    pub fn on_copy(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Box::new(handler));
        self
    }

    /// Shows an Apply button.
    pub fn on_apply(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_apply = Some(Box::new(handler));
        self
    }

    /// Shows an Insert button.
    pub fn on_insert(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_insert = Some(Box::new(handler));
        self
    }
}

impl Styled for CodeBlock {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn part(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

/// The "Copied" flag: a generation counter so an older timer never clears a newer copy.
#[derive(Default)]
struct Copied {
    on: bool,
    generation: u32,
}

impl RenderOnce for CodeBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let CodeBlock {
            id,
            code,
            lines,
            language,
            filename,
            variant,
            show_line_numbers,
            max_height,
            wrap,
            applied,
            label,
            live,
            on_copy,
            on_apply,
            on_insert,
            style,
        } = self;
        let lang = language.unwrap_or(if variant == CodeVariant::Diff { Language::Diff } else { Language::Plain });
        let copied = window.use_keyed_state(part(&id, "copied"), cx, |_, _| Copied::default());
        let is_copied = copied.read(cx).on;

        let mono_family = cx.theme().font.mono.clone();
        let mono = font(mono_family.clone());
        // Diff fills and pre-tokenized lines need the line structure; plain code only needs the cached joined text.
        let needs_lines = live || lines.is_some() || variant == CodeVariant::Diff || (wrap && show_line_numbers);
        let rows: Option<Arc<[HighlightedLine]>> = match lines {
            Some(lines) => Some(lines),
            None if live => Some(horizon_text::highlight(&code, lang).into()),
            None if needs_lines => Some(highlighted(&code, lang, cx)),
            None => None,
        };
        let joined = match &rows {
            Some(_) if wrap => None,
            Some(rows) => Some(Arc::new(horizon_text::styled_code_from_lines(rows, &mono, &cx.theme().color))),
            None => Some(styled_code(&code, lang, &mono, cx)),
        };
        let line_count = rows.as_ref().map_or_else(|| joined.as_ref().map_or(1, |j| j.line_count), |r| r.len()).max(1);

        let theme = cx.theme();
        let c = &theme.color;
        let (inset, panel, fg, muted, subtle, success) = (c.inset, c.panel, c.fg, c.fg_muted, c.fg_subtle, c.success);
        let (sm, xs, radius) = (theme.text.sm, theme.text.xs, theme.radius.card);
        let colors = theme.color;

        // --- header
        let lang_label: SharedString = if lang == Language::Plain { "text".into() } else { lang.name().into() };
        let copy_button = {
            let code = code.clone();
            let copied = copied.clone();
            let icon = if is_copied {
                Icon::new(IconName::Check).size(sp(14.)).color(success).into_any_element()
            } else {
                Icon::new(IconName::Copy).size(sp(14.)).into_any_element()
            };
            Button::new(part(&id, "copy"), if is_copied { "Copied" } else { "Copy" })
                .size(Size::Sm)
                .variant(ButtonVariant::Ghost)
                .leading_element(icon)
                .aria_label("Copy code")
                .on_click(move |_, window, cx| {
                    if let Some(on_copy) = &on_copy {
                        on_copy(&code, window, cx);
                    }
                    cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
                    let generation = copied.update(cx, |state, cx| {
                        state.on = true;
                        state.generation = state.generation.wrapping_add(1);
                        cx.notify();
                        state.generation
                    });
                    let copied = copied.clone();
                    cx.spawn(async move |cx| {
                        cx.background_executor().timer(COPIED_FOR).await;
                        copied
                            .update(cx, |state, cx| {
                                if state.generation == generation {
                                    state.on = false;
                                    cx.notify();
                                }
                            });
                    })
                    .detach();
                })
        };
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(8.))
            .h(sp(32.))
            .pl(sp(12.))
            .pr(sp(6.))
            .bg(panel)
            .when_some(filename.clone(), |this, name| {
                this.child(FileIcon::new(file_kind_from_name(&name))).child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_size(px(sm.size))
                        .line_height(px(sm.line_height))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(web_text(name)),
                )
            })
            .child(
                Text::new(lang_label)
                    .caps()
                    .size(TextSize::Xs)
                    .color(if filename.is_some() { subtle } else { muted }),
            )
            .child(div().flex_1())
            .when(applied, |this| {
                this.child(Badge::new("Applied").tone(Tone::Success).size(BadgeSize::Sm).icon(IconName::Check))
            })
            .child(copy_button)
            .when_some(on_insert, |this, on_insert| {
                this.child(
                    Button::new(part(&id, "insert"), "Insert")
                        .size(Size::Sm)
                        .variant(ButtonVariant::Ghost)
                        .on_click(on_insert),
                )
            })
            .when_some(on_apply.filter(|_| !applied), |this, on_apply| {
                this.child(
                    Button::new(part(&id, "apply"), "Apply").size(Size::Sm).variant(ButtonVariant::Ai).on_click(on_apply),
                )
            });

        // --- body
        let gutter = show_line_numbers.then(|| {
            let numbers: String = (1..=line_count).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
            div()
                .flex_none()
                .w(px(GUTTER_W))
                .pr(sp(12.))
                .flex()
                .justify_end()
                .text_size(px(xs.size))
                .line_height(px(LINE_H))
                .text_color(subtle)
                .font_features(tabular())
                // Web: each number is an `xs` (14px line) box at the top of its 20px row, 3px above a centred glyph.
                // optical: lifts each 14px number box 3px to sit at the top of its 20px row
                .mt(sp(-3.))
                .text_right()
                .child(web_text(SharedString::from(numbers)))
        });
        let code_pad_l = if show_line_numbers { 0. } else { 12. };
        let fills = (variant == CodeVariant::Diff).then(|| diff_fills(rows.as_deref().unwrap_or(&[]), &colors));

        let content: AnyElement = match (&joined, &rows) {
            (Some(joined), _) => {
                // Unwrapped code is a `CodeText`: its shaping is kept app-wide, so reopening a chat does not shape it again.
                let body = if wrap {
                    web_text(StyledText::new(joined.text.clone()).with_runs(joined.runs.clone())).into_any_element()
                } else {
                    CodeText::new(joined.text.clone(), joined.runs.clone()).into_any_element()
                };
                let text = div()
                    .pl(sp(code_pad_l))
                    .pr(sp(12.))
                    .when(wrap, |this| this.flex_1().min_w_0())
                    .when(!wrap, |this| this.flex_none())
                    .child(body);
                div()
                    .relative()
                    .flex()
                    .when(!wrap, |this| this.flex_none().min_w_full())
                    .children(fills.into_iter().flatten())
                    .children(gutter)
                    .child(text)
                    .into_any_element()
            }
            (None, Some(rows)) => {
                // Wrap with line numbers or diff fills: one row per line so each wraps on its own.
                let row_els = rows.iter().enumerate().map(|(ix, line)| {
                    let fill = (variant == CodeVariant::Diff).then_some(line.diff).flatten().map(|k| diff_background(k, &colors));
                    div()
                        .flex()
                        .when_some(fill, |this, fill| this.bg(fill))
                        .when(show_line_numbers, |this| {
                            this.child(
                                div()
                                    .flex_none()
                                    .w(px(GUTTER_W))
                                    .pr(sp(12.))
                                    .flex()
                                    .justify_end()
                                    .text_size(px(xs.size))
                                    .line_height(px(xs.line_height))
                                    .text_color(subtle)
                                    .font_features(tabular())
                                    .child(web_text(SharedString::from((ix + 1).to_string()))),
                            )
                        })
                        .child(
                            div().flex_1().min_w_0().pl(sp(code_pad_l)).pr(sp(12.)).child(web_text(
                                StyledText::new(if line.text.is_empty() { " ".into() } else { SharedString::from(line.text.clone()) })
                                    .with_runs(if line.text.is_empty() {
                                        Vec::new()
                                    } else {
                                        code_runs(line, &mono, &colors)
                                    }),
                            )),
                        )
                });
                div().flex().flex_col().children(row_els).into_any_element()
            }
            (None, None) => div().into_any_element(),
        };

        let region_label: SharedString =
            label.unwrap_or_else(|| filename.as_ref().map_or("Code".into(), |name| format!("{name} source").into()));
        let group_label: SharedString =
            filename.clone().unwrap_or_else(|| format!("{} code", lang.name()).into());
        let body = div()
            .id(part(&id, "body"))
            .role(Role::Region)
            .aria_label(region_label)
            .min_h_0()
            .py(sp(PAD_Y))
            .font_family(mono_family)
            .text_size(px(sm.size))
            .line_height(px(LINE_H))
            .text_color(fg)
            .when(!wrap, |this| this.flex().overflow_x_scroll())
            .when_some(max_height, |this, h| this.max_h(h).overflow_y_scroll())
            .when(!wrap && max_height.is_none(), |this| this.restrict_scroll_to_axis())
            .child(content);

        let mut root = div()
            .id(id.clone())
            .role(Role::Group)
            .aria_label(group_label)
            .flex()
            .flex_col()
            .min_w_0()
            .overflow_hidden()
            .rounded(px(radius))
            .bg(inset)
            .text_color(fg)
            .child(header)
            .child(body);
        root.style().refine(&style);
        root
    }
}

/// One fill per added/removed line, absolute behind the text (the content box starts at the first line).
fn diff_fills(rows: &[HighlightedLine], colors: &horizon_core::Colors) -> impl Iterator<Item = gpui::Div> {
    let fills: Vec<(usize, Hsla)> = rows
        .iter()
        .enumerate()
        .filter_map(|(ix, line)| line.diff.map(|kind: DiffKind| (ix, diff_background(kind, colors))))
        .collect();
    fills.into_iter().map(|(ix, fill)| {
        div().absolute().left_0().right_0().top(px(ix as f32 * LINE_H)).h(px(LINE_H)).bg(fill)
    })
}
