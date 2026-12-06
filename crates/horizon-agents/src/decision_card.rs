//! `DecisionCard` (web `ai/DecisionCard.tsx`): a choice for the user to make. It is [`crate::Question`]'s
//! single-answer case and draws its options with Question's rows ([`crate::question`]'s `option_row`, web
//! `OptionRow`): one list with a 1 px `line` ring and radius `card`, radio rows (min 40 / 48 narrow), "★ Recommended",
//! the description beside the label while closed, the trade-offs (description, Gains / Costs box, effort footnote) on
//! the open row, the picked row `accent` 7%, "Your pick" on the open picked row. No Other, Tell me more or thread.
//!
//! Card: core [`Card`] (its padding), gap 12; header: a 16 sparkle `ai-2` and the title 14/600. Footer: a
//! right-aligned primary Confirm, 26 high (narrow, under 512 px of its own width: 36 high), disabled with nothing
//! picked; Confirm does not collapse the card.
//!
//! Value flow: controlled (`value` + `on_value_change`) or uncontrolled (`default_value`, else the recommended option,
//! else the first, kept in keyed element state). The picked row starts open; picking a row opens it (and closes the
//! other); the chevron opens and closes a row alone. Each row is a tab stop; click, Enter or Space picks it; arrow
//! keys move between the rows and pick them (radio group). `on_confirm` gets the selected id.

use horizon_core::sp;
use crate::marks::card_title;
use crate::question::{NARROW_BELOW, QuestionOption, Row, arrow_step, option_row, width_probe};
use gpui::{
    AnyElement, App, ElementId, IntoElement, KeyDownEvent, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::*, px,
};
use horizon_chat::look::ring;
use horizon_core::components::{Button, ButtonVariant, Card, IconName};
use horizon_core::{ActiveTheme, Size};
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

        // The open row: the picked one to start with; picking another opens it instead.
        let open = window.use_keyed_state((id.clone(), "open"), cx, {
            let current = current.clone();
            move |_, _| (!current.is_empty()).then_some(current)
        });
        let narrow_state = window.use_keyed_state((id.clone(), "narrow"), cx, |_, _| false);
        let narrow = *narrow_state.read(cx);

        // One setter for clicks and arrow keys: updates the uncontrolled value, opens the row, reports the change.
        let set: Rc<dyn Fn(&SharedString, &mut Window, &mut App)> = {
            let (local, open) = (local.clone(), open.clone());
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
                open.update(cx, |open, cx| {
                    *open = Some(next.clone());
                    cx.notify();
                });
                if let Some(handler) = &on_change {
                    handler(next, window, cx);
                }
            })
        };

        let opened = open.read(cx).clone();
        let count = options.len();
        let mut handles = Vec::with_capacity(count);
        let rows: Vec<AnyElement> = options
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let option = QuestionOption {
                    id: o.id.clone(),
                    label: o.title.clone(),
                    description: (!o.description.is_empty()).then(|| o.description.clone()),
                    pros: o.pros.clone(),
                    cons: o.cons.clone(),
                    recommended: o.recommended,
                    effort: o.effort,
                    detail: None,
                };
                let (set, pick_id) = (set.clone(), o.id.clone());
                let (toggle, toggle_id) = (open.clone(), o.id.clone());
                let row_id: ElementId = (id.clone(), SharedString::from(format!("option-{}", o.id))).into();
                let (element, handle) = option_row(
                    &option,
                    Row {
                        id: row_id,
                        on: current == o.id,
                        multiple: false,
                        disabled: false,
                        open: option.has_details() && opened.as_ref() == Some(&o.id),
                        narrow,
                        first: i == 0,
                        last: i + 1 == count,
                        on_pick: Rc::new(move |window, cx| set(&pick_id, window, cx)),
                        on_open: Rc::new(move |next, _, cx| {
                            let id = toggle_id.clone();
                            toggle.update(cx, |open, cx| {
                                *open = next.then_some(id);
                                cx.notify();
                            });
                        }),
                    },
                    window,
                    cx,
                );
                handles.push(handle);
                element
            })
            .collect();

        let on_key = {
            let set = set.clone();
            let ids: Rc<[SharedString]> = options.iter().map(|o| o.id.clone()).collect();
            let handles: Rc<[gpui::FocusHandle]> = handles.into();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if let Some(to) = arrow_step(event, &handles, window) {
                    cx.stop_propagation();
                    window.focus(&handles[to], cx);
                    set(&ids[to], window, cx);
                }
            }
        };

        let confirm = {
            let current = current.clone();
            Button::new((id.clone(), "confirm"), "Confirm")
                .variant(ButtonVariant::Primary)
                .size(if narrow { Size::Lg } else { Size::Sm })
                .when(narrow, |b| b.px(sp(16.)))
                .disabled(current.is_empty())
                .when_some(on_confirm, |this, handler| this.on_click(move |_, window, cx| handler(&current, window, cx)))
        };

        let theme = cx.theme();
        let c = &theme.color;
        // Measured on the title row, inside the card's 16 px padding; the web queries the card itself.
        let probe = width_probe(narrow_state.downgrade(), |narrow: &mut bool, width| {
            let next = width + 32. < NARROW_BELOW;
            std::mem::replace(narrow, next) != next
        });
        Card::new(id.clone())
            .child(div().relative().child(probe).child(card_title(IconName::Sparkles, c.ai_2, title, None, theme)))
            .child(
                div()
                    .id((id.clone(), "options"))
                    .flex()
                    .flex_col()
                    .rounded(px(theme.radius.card))
                    .bg(c.surface)
                    .shadow(vec![ring(1., c.line)])
                    .on_key_down(on_key)
                    .children(rows),
            )
            .child(div().flex().justify_end().child(confirm))
    }
}
