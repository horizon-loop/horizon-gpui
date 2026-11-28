//! `DecisionCard` (web `ai/DecisionCard.tsx`, GPUIX `ai/DecisionCard.tsx`): a choice for the user to make: radio
//! cards with pros and cons, the recommended one marked, and a Confirm button.
//!
//! Option look: `rounded-hz-card bg-hz-surface p-3.5`, plain `ring-1 ring-hz-line shadow-hz-1`, the recommended one
//! the AI gradient ring; the selected one lifts (`-translate-y-px shadow-hz-3`, plain ring `fg` 60%). Selection is
//! neutral ink: the radio is the ink fill with a check, otherwise a well.
//!
//! Value flow: controlled (`value` + `on_value_change`) or uncontrolled (`default_value`, else the recommended option,
//! else the first, kept in keyed element state). Each option is a tab stop; click, Enter or Space selects it; arrow
//! keys move the selection between options (radio group). `on_confirm` gets the selected id.

use crate::marks::card_title;
use horizon_chat::look::{ai_ring_layers, elevation_with_ring};
use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, KeyDownEvent, ParentElement, RenderOnce, SharedString, Styled,
    Window, div, prelude::*, px,
};
use horizon_core::components::{Badge, BadgeSize, Button, ButtonVariant, Card, Icon, IconName};
use horizon_core::{ActiveTheme, Tone, interaction};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effort {
    Low,
    Medium,
    High,
}

impl Effort {
    pub fn label(self) -> &'static str {
        match self {
            Effort::Low => "Low effort",
            Effort::Medium => "Medium effort",
            Effort::High => "High effort",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecisionOption {
    pub id: SharedString,
    pub title: SharedString,
    pub description: SharedString,
    pub pros: Vec<SharedString>,
    pub cons: Vec<SharedString>,
    pub recommended: bool,
    pub effort: Option<Effort>,
}

impl DecisionOption {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>, description: impl Into<SharedString>) -> Self {
        DecisionOption {
            id: id.into(),
            title: title.into(),
            description: description.into(),
            pros: Vec::new(),
            cons: Vec::new(),
            recommended: false,
            effort: None,
        }
    }

    pub fn pros(mut self, pros: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.pros = pros.into_iter().map(Into::into).collect();
        self
    }

    pub fn cons(mut self, cons: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.cons = cons.into_iter().map(Into::into).collect();
        self
    }

    pub fn recommended(mut self, recommended: bool) -> Self {
        self.recommended = recommended;
        self
    }

    pub fn effort(mut self, effort: Effort) -> Self {
        self.effort = Some(effort);
        self
    }
}

type IdHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct DecisionCard {
    id: ElementId,
    options: Vec<DecisionOption>,
    title: SharedString,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    on_value_change: Option<IdHandler>,
    on_confirm: Option<IdHandler>,
}

impl DecisionCard {
    pub fn new(id: impl Into<ElementId>, options: impl IntoIterator<Item = DecisionOption>) -> Self {
        DecisionCard {
            id: id.into(),
            options: options.into_iter().collect(),
            title: SharedString::default(),
            value: None,
            default_value: None,
            on_value_change: None,
            on_confirm: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The selected option id. Controlled when set.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// The initial selection (uncontrolled). Default: the recommended option, else the first.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    pub fn on_value_change(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    pub fn on_confirm(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for DecisionCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let DecisionCard { id, options, title, value, default_value, on_value_change, on_confirm } = self;
        let initial = default_value
            .or_else(|| options.iter().find(|o| o.recommended).map(|o| o.id.clone()))
            .or_else(|| options.first().map(|o| o.id.clone()))
            .unwrap_or_default();
        let local = window.use_keyed_state((id.clone(), "value"), cx, |_, _| initial);
        let controlled = value.is_some();
        let current = value.unwrap_or_else(|| local.read(cx).clone());

        // One setter for clicks and arrow keys: updates the uncontrolled value, reports the change.
        let set: Rc<dyn Fn(&SharedString, &mut Window, &mut App)> = {
            let local = local.clone();
            let on_change = on_value_change.clone();
            Rc::new(move |next: &SharedString, window: &mut Window, cx: &mut App| {
                if !controlled {
                    local.update(cx, |v, cx| {
                        if *v != *next {
                            *v = next.clone();
                            cx.notify();
                        }
                    });
                }
                if let Some(handler) = &on_change {
                    handler(next, window, cx);
                }
            })
        };

        let focuses: Vec<_> = options
            .iter()
            .map(|o| interaction::focus(&(id.clone(), SharedString::from(format!("opt-{}", o.id))).into(), window, cx))
            .collect();
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let radius = theme.radius.card;
        let ids: Rc<[SharedString]> = options.iter().map(|o| o.id.clone()).collect();
        let handles: Rc<[gpui::FocusHandle]> = focuses.iter().map(|f| f.handle.clone()).collect();

        let rows: Vec<AnyElement> = options
            .iter()
            .zip(focuses.iter())
            .map(|(o, focus)| {
                let selected = current == o.id;
                let level = if selected { 3 } else { 1 };
                // `hz-ai-ring shadow-hz-N` keeps the elevation's own ring; `ring-1 ring-*` replaces it.
                let shadows = if o.recommended {
                    theme.depth.elevation[level].box_shadows()
                } else {
                    elevation_with_ring(theme, level, if selected { c.fg.opacity(0.6) } else { c.line })
                };
                let radio = div()
                    .mt(px(2.))
                    .size(px(16.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .map(|this| {
                        if selected {
                            let fill = theme.depth.ink.face.background().unwrap_or_else(|| c.ink.into());
                            this.bg(fill).text_color(c.on_ink).child(Icon::new(IconName::Check).size(px(10.)))
                        } else {
                            this.bg(c.well).shadow(theme.depth.well.box_shadows())
                        }
                    });
                let mut head = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(t.md.size))
                            .line_height(px(t.md.line_height))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg)
                            .child(o.title.clone()),
                    );
                if o.recommended {
                    head = head.child(Badge::new("Recommended").tone(Tone::Ai).size(BadgeSize::Sm).icon(IconName::Sparkles));
                }
                if let Some(effort) = o.effort {
                    head = head.child(div().ml_auto().child(Badge::new(effort.label()).tone(Tone::Neutral).size(BadgeSize::Sm)));
                }
                let note = |icon: IconName, icon_color, color, text: &SharedString| {
                    div()
                        .flex()
                        .items_start()
                        .gap(px(6.))
                        .text_size(px(t.sm.size))
                        .line_height(px(t.sm.line_height))
                        .text_color(color)
                        // optical: 1px drop centres the 14px icon on the text's first line
                        .child(div().mt(px(1.)).child(Icon::new(icon).size(px(14.)).color(icon_color)))
                        .child(text.clone())
                };
                let notes = (!o.pros.is_empty() || !o.cons.is_empty()).then(|| {
                    let success = Tone::Success.colors(theme).fg;
                    div()
                        .flex()
                        .gap(px(16.))
                        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(4.)).children(
                            o.pros.iter().map(|p| note(IconName::Check, success, c.fg, p)),
                        ))
                        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(4.)).children(
                            o.cons.iter().map(|p| note(IconName::Minus, c.fg_subtle, c.fg_muted, p)),
                        ))
                });
                let body = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .gap(px(8.))
                    .child(head)
                    .child(
                        div()
                            .text_size(px(t.base.size))
                            .line_height(px(t.base.line_height))
                            .text_color(c.fg_muted)
                            .child(o.description.clone()),
                    )
                    .children(notes);
                let set = set.clone();
                let option_id = o.id.clone();
                div()
                    .id((id.clone(), SharedString::from(format!("option-{}", o.id))))
                    .relative()
                    .when(selected, |this| this.top(px(-1.)))
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .rounded(px(radius))
                    .bg(c.surface)
                    // web: p-3.5
                    .p(px(14.))
                    .shadow(shadows)
                    .cursor_pointer()
                    .track_focus(&focus.handle)
                    .on_click(move |_, window, cx| set(&option_id, window, cx))
                    .when(o.recommended, |this| this.children(ai_ring_layers(radius, c.surface, theme)))
                    .child(radio)
                    .child(body)
                    .when(focus.visible, |this| this.child(interaction::focus_ring(radius, c.focus_ring)))
                    .into_any_element()
            })
            .collect();

        let on_key = {
            let set = set.clone();
            let ids = ids.clone();
            let handles = handles.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let step: isize = match event.keystroke.key.as_str() {
                    "down" | "right" => 1,
                    "up" | "left" => -1,
                    _ => return,
                };
                let Some(at) = handles.iter().position(|h| h.is_focused(window)) else { return };
                let n = ids.len() as isize;
                let to = ((at as isize + step).rem_euclid(n)) as usize;
                cx.stop_propagation();
                window.focus(&handles[to], cx);
                set(&ids[to], window, cx);
            }
        };

        let confirm = {
            let current = current.clone();
            Button::new((id.clone(), "confirm"), "Confirm")
                .variant(ButtonVariant::Primary)
                .disabled(current.is_empty())
                .when_some(on_confirm, |this, handler| this.on_click(move |_, window, cx| handler(&current, window, cx)))
        };

        Card::new(id.clone())
            .child(card_title(IconName::Sparkles, c.ai_2, title, None, theme))
            .child(div().id((id.clone(), "options")).flex().flex_col().gap(px(10.)).on_key_down(on_key).children(rows))
            .child(div().flex().justify_end().child(confirm))
    }
}
