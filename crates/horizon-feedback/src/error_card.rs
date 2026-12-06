//! `ErrorCard`: a failure summary with an expandable stack trace, Retry and Copy (web `feedback/ErrorCard.tsx`).
//!
//! A core [`Card`] whose title is the danger glyph + title in `danger-fg`, the message in `text-md fg-muted`, and the
//! stack behind a link-style disclosure (web `Collapsible variant="link"`: chevron 14 + "Stack trace" in `text-sm
//! fg-muted`, `fg` on hover) over an `inset` mono block. Copy writes the stack (or the message) to the clipboard
//! and shows "Copied" for 1.5 s.

use horizon_core::sp;
use gpui::{
    App, ClickEvent, ClipboardItem, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Refineable,
    RenderOnce, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, prelude::FluentBuilder,
    px,
};
use horizon_core::components::text::web_text;
use horizon_core::prelude::{Button, ButtonVariant, Card, Icon, IconName};
use horizon_core::{ActiveTheme, Size};
use std::rc::Rc;
use std::time::Duration;

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;
type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

const COPIED_FOR: Duration = Duration::from_millis(1500);

#[derive(Default)]
struct ErrorCardState {
    /// Uncontrolled stack-open value; `None` until the first render applies `default_open`.
    open: Option<bool>,
    /// Bumped on each copy; the "Copied" label shows while the latest copy's timer runs.
    copied: Option<u32>,
    copies: u32,
}

#[derive(IntoElement)]
pub struct ErrorCard {
    id: ElementId,
    title: SharedString,
    message: Option<SharedString>,
    stack: Option<SharedString>,
    on_retry: Option<Callback>,
    on_report: Option<Callback>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChange>,
    style: StyleRefinement,
}

impl ErrorCard {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        ErrorCard {
            id: id.into(),
            title: title.into(),
            message: None,
            stack: None,
            on_retry: None,
            on_report: None,
            open: None,
            default_open: false,
            on_open_change: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Multi-line stack trace shown under the "Stack trace" disclosure.
    pub fn stack(mut self, stack: impl Into<SharedString>) -> Self {
        self.stack = Some(stack.into());
        self
    }

    pub fn on_retry(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(listener));
        self
    }

    /// Adds a ghost "Report" button.
    pub fn on_report(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_report = Some(Rc::new(listener));
        self
    }

    /// Controlled stack-open state; pair with [`ErrorCard::on_open_change`].
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(listener));
        self
    }
}

impl Styled for ErrorCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ErrorCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state((self.id.clone(), "hz-error-card"), cx, |_, _| ErrorCardState::default());
        let default_open = self.default_open;
        let stored = state.update(cx, |s, _| *s.open.get_or_insert(default_open));
        let open = self.open.unwrap_or(stored);
        let copied = state.read(cx).copied.is_some();

        let theme = cx.theme();
        let c = &theme.color;
        let (md, sm, xs) = (theme.text.md, theme.text.sm, theme.text.xs);
        let id = self.id;

        let title = div()
            .flex()
            .items_center()
            .gap(sp(8.))
            .min_w_0()
            .text_size(px(md.size))
            .line_height(px(md.line_height))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c.danger_fg)
            .child(Icon::new(IconName::Error).size(sp(16.)))
            .child(div().truncate().child(web_text(self.title)));

        let message = self.message.clone().map(|message| {
            div().text_size(px(md.size)).line_height(px(md.line_height)).text_color(c.fg_muted).child(web_text(message))
        });

        let stack = self.stack.clone().map(|stack| {
            let toggle_state = state.downgrade();
            let controlled = self.open.is_some();
            let on_open_change = self.on_open_change.clone();
            let (muted, fg) = (c.fg_muted, c.fg);
            let trigger = div()
                .id((id.clone(), "hz-error-stack"))
                .debug_selector(|| "hz-error-stack-toggle".into())
                .flex()
                .w_auto()
                .flex_none()
                .self_start()
                .items_center()
                .gap(sp(4.))
                .rounded(px(theme.radius.chip))
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .text_color(muted)
                .cursor_pointer()
                .hover(move |s| s.text_color(fg))
                .on_click(move |_: &ClickEvent, window, cx| {
                    let next = !open;
                    if !controlled {
                        let _ = toggle_state.update(cx, |s, cx| {
                            s.open = Some(next);
                            cx.notify();
                        });
                    }
                    if let Some(listener) = &on_open_change {
                        listener(next, window, cx);
                    }
                })
                .child(Icon::new(if open { IconName::ChevronDown } else { IconName::ChevronRight }).size(sp(14.)))
                .child(web_text("Stack trace"));
            let block = open.then(|| {
                div()
                    .id((id.clone(), "hz-error-stack-block"))
                    .debug_selector(|| "hz-error-stack-block".into())
                    .overflow_x_scroll()
                    .rounded(px(theme.radius.field))
                    .bg(c.inset)
                    .p(sp(12.))
                    .font_family(theme.font.mono.clone())
                    .text_size(px(xs.size))
                    .line_height(px(xs.line_height))
                    .text_color(c.fg_muted)
                    .child(
                        div().flex().flex_col().flex_none().children(
                            stack
                                .split('\n')
                                .map(|line| {
                                    div().whitespace_nowrap().child(web_text(SharedString::from(line.to_string())))
                                }),
                        ),
                    )
            });
            div().flex().flex_col().gap(sp(8.)).child(trigger).children(block)
        });

        let copy_text = self.stack.or(self.message).unwrap_or_default();
        let copy_state = state.downgrade();
        let on_retry = self.on_retry;
        let footer = div()
            .flex()
            .items_center()
            .gap(sp(8.))
            .child(
                Button::new((id.clone(), "hz-error-retry"), "Retry")
                    .size(Size::Sm)
                    .leading(IconName::Refresh)
                    .on_click(move |_, window, cx| {
                        if let Some(listener) = &on_retry {
                            listener(window, cx);
                        }
                    }),
            )
            .child(
                div().debug_selector(|| "hz-error-copy".into()).child(
                    Button::new((id.clone(), "hz-error-copy"), if copied { "Copied" } else { "Copy" })
                        .size(Size::Sm)
                        .variant(ButtonVariant::Ghost)
                        .leading(if copied { IconName::Check } else { IconName::Copy })
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy_text.to_string()));
                            let _ = copy_state.update(cx, |s, cx| {
                                s.copies += 1;
                                let copy = s.copies;
                                s.copied = Some(copy);
                                cx.notify();
                                cx.spawn(async move |this, cx| {
                                    cx.background_executor().timer(COPIED_FOR).await;
                                    let _ = this.update(cx, |s, cx| {
                                        if s.copied == Some(copy) {
                                            s.copied = None;
                                            cx.notify();
                                        }
                                    });
                                })
                                .detach();
                            });
                        }),
                ),
            )
            .when_some(self.on_report, |this, on_report| {
                this.child(
                    Button::new((id.clone(), "hz-error-report"), "Report")
                        .size(Size::Sm)
                        .variant(ButtonVariant::Ghost)
                        .on_click(move |_, window, cx| on_report(window, cx)),
                )
            });

        let mut card = Card::new(id.clone()).w_full().footer(footer);
        card.style().refine(&self.style);
        card.child(title).children(message).children(stack)
    }
}
