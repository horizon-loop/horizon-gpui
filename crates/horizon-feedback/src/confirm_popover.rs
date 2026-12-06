//! `ConfirmPopover`: a compact "are you sure" popover anchored to its trigger (web `feedback/ConfirmPopover.tsx`).
//!
//! Built on the core [`Popover`] (overlay host: placement below-start 6px, outside press and Escape dismiss, focus
//! return). The trigger is a core [`Button`] whose own activation (click, Enter, Space) toggles the popover. Opening
//! focuses Cancel (Radix autofocus). Cancel closes it; Confirm runs `on_confirm`, then closes it.

use horizon_core::sp;
use gpui::{
    App, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, div, prelude::FluentBuilder, px,
};
use horizon_core::components::text::web_text;
use horizon_core::infra::overlay;
use horizon_core::prelude::{Button, ButtonVariant, InitialFocus, Popover};
use horizon_core::{ActiveTheme, Size};
use std::rc::Rc;

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;
type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Confirm button colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ConfirmTone {
    #[default]
    Danger,
    Accent,
}

#[derive(IntoElement)]
pub struct ConfirmPopover {
    id: ElementId,
    trigger: Button,
    title: SharedString,
    description: Option<SharedString>,
    confirm_label: SharedString,
    cancel_label: SharedString,
    tone: ConfirmTone,
    on_confirm: Option<Callback>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChange>,
}

impl ConfirmPopover {
    /// `trigger` opens it (its own `on_click` is replaced).
    pub fn new(id: impl Into<ElementId>, trigger: Button, title: impl Into<SharedString>) -> Self {
        ConfirmPopover {
            id: id.into(),
            trigger,
            title: title.into(),
            description: None,
            confirm_label: "Confirm".into(),
            cancel_label: "Cancel".into(),
            tone: ConfirmTone::Danger,
            on_confirm: None,
            open: None,
            default_open: false,
            on_open_change: None,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn confirm_label(mut self, label: impl Into<SharedString>) -> Self {
        self.confirm_label = label.into();
        self
    }

    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel_label = label.into();
        self
    }

    pub fn tone(mut self, tone: ConfirmTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn on_confirm(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(listener));
        self
    }

    /// Controlled open state; pair with [`ConfirmPopover::on_open_change`].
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

impl RenderOnce for ConfirmPopover {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let ConfirmPopover {
            id,
            trigger,
            title,
            description,
            confirm_label,
            cancel_label,
            tone,
            on_confirm,
            open,
            default_open,
            on_open_change,
        } = self;
        let content_id = id.clone();
        let popover = Popover::new(id, move |_, cx| {
            let theme = cx.theme();
            let (md, sm) = (theme.text.md, theme.text.sm);
            let muted = theme.color.fg_muted;
            // A press inside the panel closed every layer above it, so the panel is the top layer.
            let close = |window: &mut Window, cx: &mut App| {
                if let Some(&top) = overlay::open_ids(window, cx).last() {
                    overlay::close(top, window, cx);
                }
            };
            let on_confirm = on_confirm.clone();
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(md.size))
                        .line_height(px(md.line_height))
                        .font_weight(FontWeight::MEDIUM)
                        .child(web_text(title.clone())),
                )
                .when_some(description.clone(), |this, description| {
                    this.child(
                        div()
                            .mt(sp(4.))
                            .text_size(px(sm.size))
                            .line_height(px(sm.line_height))
                            .text_color(muted)
                            .child(web_text(description)),
                    )
                })
                .child(
                    div()
                        .mt(sp(12.))
                        .flex()
                        .justify_end()
                        .gap(sp(8.))
                        .child(
                            div().debug_selector(|| "hz-confirm-cancel".into()).child(
                                Button::new((content_id.clone(), "hz-confirm-cancel"), cancel_label.clone())
                                    .variant(ButtonVariant::Ghost)
                                    .size(Size::Sm)
                                    .on_click(move |_, window, cx| close(window, cx)),
                            ),
                        )
                        .child(
                            div().debug_selector(|| "hz-confirm-ok".into()).child(
                                Button::new((content_id.clone(), "hz-confirm-ok"), confirm_label.clone())
                                    .variant(match tone {
                                        ConfirmTone::Danger => ButtonVariant::Danger,
                                        ConfirmTone::Accent => ButtonVariant::Accent,
                                    })
                                    .size(Size::Sm)
                                    .on_click(move |_, window, cx| {
                                        if let Some(listener) = &on_confirm {
                                            listener(window, cx);
                                        }
                                        close(window, cx);
                                    }),
                            ),
                        ),
                )
        })
        .default_open(default_open)
        // Radix autofocus: the first button, Cancel, takes focus on open (Enter on the trigger never confirms).
        .initial_focus(InitialFocus::FirstTabStop)
        .trigger_with(move |handle| trigger.on_click(move |_, window, cx| handle.toggle(window, cx)));
        let popover = match open {
            Some(open) => popover.open(open),
            None => popover,
        };
        match on_open_change {
            Some(listener) => popover.on_open_change(move |open, window, cx| listener(open, window, cx)),
            None => popover,
        }
    }
}
