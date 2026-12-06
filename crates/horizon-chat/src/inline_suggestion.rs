//! `InlineSuggestion` (web `ai/InlineSuggestion.tsx`; GPUIX `ai/InlineSuggestion.tsx`): a code excerpt with a ghosted
//! AI suggestion and a key hint tray.
//!
//! Web look: `relative rounded-hz-card pb-3` (the focus ring goes round all of it). The code box is `rounded-hz-card
//! bg-hz-surface py-2.5 font-hz-mono text-hz-base leading-[21px] shadow-hz-1`, plus `hz-ai-ring` while pending. Each
//! row: a 40px line number (`pr-3 text-right text-hz-xs text-hz-fg-subtle hz-tabular`, at the top of the 21px row)
//! and the code (`whitespace-pre pr-4`), syntax-coloured; suggested rows while pending are `italic text-hz-fg-subtle`
//! with a 2px AI bar at the left edge. While pending, a tray hint (`hz-tray absolute bottom-0 right-3 h-6 rounded-full
//! px-2.5 gap-2 text-hz-xs text-hz-fg-muted`) lists Tab accept, Esc dismiss and, with alternatives, ⌥↓ next (i/n).
//!
//! Keyboard: while the suggestion is pending the focused group owns Tab (accept), Escape (dismiss) and Option+Down
//! (next, with more than one alternative), bound in its own key context, deeper than gpui-base's Tab cycling and the
//! overlay host's Escape. Accepted or dismissed, it drops the context and owns nothing, so Tab and Escape behave
//! natively again. A new `suggestion` (the host moved to the next alternative) is pending again.

use horizon_core::sp;
use crate::look::ai_ring_layers;
use gpui::{
    App, ElementId, FontStyle, IntoElement, KeyBinding, ParentElement, Refineable, RenderOnce, Role, SharedString,
    StyleRefinement, Styled, StyledText, TextRun, Window, div, prelude::*, px,
};
use horizon_core::components::text::web_text;
use horizon_core::components::{Kbd, Text, TextSize};
use horizon_core::{ActiveTheme, Surface, interaction};
use horizon_text::{HighlightedLine, code_runs};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

mod keys {
    use gpui::actions;
    actions!(horizon_chat_inline_suggestion, [Accept, Dismiss, NextSuggestion]);
}
use keys::{Accept, Dismiss, NextSuggestion};

const CONTEXT: &str = "HzInlineSuggestion";
/// Web `leading-[21px]`.
const LINE_H: f32 = 21.;

struct Bound;
impl gpui::Global for Bound {}

/// Binds the suggestion keys the first time one renders.
fn bind_keys(cx: &mut App) {
    if cx.has_global::<Bound>() {
        return;
    }
    cx.set_global(Bound);
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("tab", Accept, context),
        KeyBinding::new("escape", Dismiss, context),
        KeyBinding::new("alt-down", NextSuggestion, context),
    ]);
}

type Handler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Where the suggestion stands (web `state`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Status {
    #[default]
    Pending,
    Accepted,
    Dismissed,
}

/// Kept in keyed element state: the status and the suggestion it belongs to.
#[derive(Default)]
struct State {
    status: Status,
    seen: u64,
}

#[derive(IntoElement)]
pub struct InlineSuggestion {
    id: ElementId,
    before: Vec<HighlightedLine>,
    suggestion: Vec<HighlightedLine>,
    on_accept: Option<Handler>,
    on_reject: Option<Handler>,
    on_next: Option<Handler>,
    index: usize,
    total: usize,
    style: StyleRefinement,
}

impl InlineSuggestion {
    pub fn new(id: impl Into<ElementId>) -> Self {
        InlineSuggestion {
            id: id.into(),
            before: Vec::new(),
            suggestion: Vec::new(),
            on_accept: None,
            on_reject: None,
            on_next: None,
            index: 1,
            total: 1,
            style: StyleRefinement::default(),
        }
    }

    /// Code above the cursor, one highlighted line each (`horizon_text::highlight`).
    pub fn before(mut self, lines: impl IntoIterator<Item = HighlightedLine>) -> Self {
        self.before = lines.into_iter().collect();
        self
    }

    /// The suggested lines, shown ghosted until accepted.
    pub fn suggestion(mut self, lines: impl IntoIterator<Item = HighlightedLine>) -> Self {
        self.suggestion = lines.into_iter().collect();
        self
    }

    /// Tab while pending.
    pub fn on_accept(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_accept = Some(Rc::new(handler));
        self
    }

    /// Escape while pending.
    pub fn on_reject(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reject = Some(Rc::new(handler));
        self
    }

    /// Option+Down while pending with more than one alternative; the host swaps `suggestion` and `index`.
    pub fn on_next(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_next = Some(Rc::new(handler));
        self
    }

    /// 1-based position among the alternatives. Default 1.
    pub fn index(mut self, index: usize) -> Self {
        self.index = index;
        self
    }

    /// Number of alternatives. Default 1.
    pub fn total(mut self, total: usize) -> Self {
        self.total = total;
        self
    }
}

impl Styled for InlineSuggestion {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn lines_key(lines: &[HighlightedLine]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    lines.hash(&mut hasher);
    hasher.finish()
}

impl RenderOnce for InlineSuggestion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let InlineSuggestion { id, before, suggestion, on_accept, on_reject, on_next, index, total, style } = self;
        bind_keys(cx);
        let focus = interaction::focus(&id, window, cx);
        let state = window.use_keyed_state((id.clone(), "state"), cx, |_, _| State::default());
        let seen = lines_key(&suggestion);
        let status = state.update(cx, |state, _| {
            if state.seen != seen {
                state.seen = seen;
                state.status = Status::Pending;
            }
            state.status
        });
        let pending = status == Status::Pending;
        let cycles = total > 1;

        let theme = cx.theme();
        let c = theme.color;
        let (radius, mono, xs, base) = (theme.radius.card, theme.font.mono.clone(), theme.text.xs, theme.text.base);
        let font = gpui::font(mono.clone());
        let ghost_font = gpui::Font { style: FontStyle::Italic, ..font.clone() };
        let shown: &[HighlightedLine] = if status == Status::Dismissed { &[] } else { &suggestion };
        let rows = before.iter().map(|line| (line, false)).chain(shown.iter().map(|line| (line, pending)));
        let rows: Vec<_> = rows
            .enumerate()
            .map(|(ix, (line, ghost))| {
                let runs = if line.text.is_empty() {
                    Vec::new()
                } else if ghost {
                    vec![TextRun {
                        len: line.text.len(),
                        font: ghost_font.clone(),
                        color: c.fg_subtle,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    }]
                } else {
                    code_runs(line, &font, &c)
                };
                let code: SharedString = if line.text.is_empty() { " ".into() } else { SharedString::from(line.text.clone()) };
                let runs = if runs.is_empty() {
                    vec![TextRun { len: 1, font: font.clone(), color: c.fg, background_color: None, underline: None, strikethrough: None }]
                } else {
                    runs
                };
                let number = SharedString::from((ix + 1).to_string());
                let number_run = TextRun {
                    len: number.len(),
                    font: if ghost { ghost_font.clone() } else { font.clone() },
                    color: c.fg_subtle,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                div()
                    .relative()
                    .flex()
                    .h(px(LINE_H))
                    .when(ghost, |this| this.child(div().absolute().top_0().bottom_0().left_0().w(px(2.)).bg(c.ai_2)))
                    .child(
                        // `hz-tabular` is a no-op here: every digit of the mono face is one cell.
                        div()
                            .flex()
                            .flex_none()
                            .justify_end()
                            .w(sp(40.))
                            .pr(sp(12.))
                            .text_size(px(xs.size))
                            .line_height(px(xs.line_height))
                            .child(web_text(StyledText::new(number).with_runs(vec![number_run]))),
                    )
                    .child(
                        div().flex_none().pr(sp(16.)).whitespace_nowrap().child(web_text(StyledText::new(code).with_runs(runs))),
                    )
            })
            .collect();

        let surface = c.surface;
        let code_box = div()
            .id((id.clone(), "code"))
            .relative()
            .overflow_x_scroll()
            .rounded(px(radius))
            .bg(surface)
            .shadow(theme.depth.elevation[1].box_shadows())
            .when(pending, |this| this.children(ai_ring_layers(radius, surface, theme)))
            .py(sp(10.))
            .font_family(mono)
            .text_size(px(base.size))
            .line_height(px(LINE_H))
            .child(div().flex().flex_col().min_w_full().children(rows));

        let hint = pending.then(|| {
            let item = |keys: Vec<&'static str>, label: SharedString| {
                div().flex().items_center().gap(sp(4.)).child(Kbd::new(keys)).child(Text::new(label).size(TextSize::Xs))
            };
            let tray = div()
                .flex()
                .items_center()
                .gap(sp(8.))
                .px(sp(10.))
                .text_color(c.fg_muted)
                .child(item(vec!["Tab"], "accept".into()))
                .child(item(vec!["Esc"], "dismiss".into()))
                .when(cycles, |this| this.child(item(vec!["⌥", "↓"], format!("next ({index}/{total})").into())));
            div().absolute().bottom_0().right(px(12.)).child(Surface::on(tray, theme.depth.tray.clone(), 12.).height(24.))
        });

        let mut shortcuts = String::from("Tab Escape");
        if cycles {
            shortcuts.push_str(" Alt+ArrowDown");
        }
        let ring = c.focus_ring;
        let mut root = div()
            .id(id)
            .role(Role::Group)
            .aria_label("Inline suggestion")
            .track_focus(&focus.handle)
            .relative()
            .pb(sp(12.))
            .rounded(px(radius))
            .when(pending, |this| {
                let (accept_state, dismiss_state) = (state.clone(), state.clone());
                this.key_context(CONTEXT)
                    .aria_keyshortcuts(shortcuts)
                    .on_action(move |_: &Accept, window, cx| {
                        accept_state.update(cx, |s, cx| {
                            s.status = Status::Accepted;
                            cx.notify();
                        });
                        if let Some(handler) = &on_accept {
                            handler(window, cx);
                        }
                    })
                    .on_action(move |_: &Dismiss, window, cx| {
                        dismiss_state.update(cx, |s, cx| {
                            s.status = Status::Dismissed;
                            cx.notify();
                        });
                        if let Some(handler) = &on_reject {
                            handler(window, cx);
                        }
                    })
                    .on_action(move |_: &NextSuggestion, window, cx| {
                        if !cycles {
                            cx.propagate();
                            return;
                        }
                        if let Some(handler) = &on_next {
                            handler(window, cx);
                        }
                    })
            });
        root.style().refine(&style);
        root.child(code_box)
            .children(hint)
            .when(focus.visible, |this| this.child(interaction::focus_ring(radius, ring)))
    }
}
