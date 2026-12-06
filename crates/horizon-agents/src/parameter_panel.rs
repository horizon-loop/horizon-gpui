//! `ParameterPanel` (web `ai/ParameterPanel.tsx`, GPUIX `ai/ParameterPanel.tsx`): generation settings: a slider per
//! field with its live formatted value, then switches; a Reset action in the card header.
//!
//! Web: a Card titled with a sliders icon (`fg-muted`) and the title, Reset (ghost, sm, undo icon) as its action;
//! `flex flex-col gap-4` of fields, each `flex flex-col gap-1.5`: a label row (`text-hz-base font-medium` label,
//! `text-hz-sm fg-muted` hint truncating, baseline-aligned, `justify-between gap-3`) over the slider with a `w-20`
//! readout; the switches (`sm`) under a hairline, `gap-2.5 pt-3.5`.
//!
//! **Stateful** (an entity): it owns one `Slider` entity per field and the switch values. Edits show at once and are
//! reported through [`ParameterPanel::on_change`] (`ParamValue::Number` / `ParamValue::Flag`); Reset puts every field
//! and option back to the values it was built with (or last set through [`ParameterPanel::set_fields`] /
//! [`ParameterPanel::set_options`]) and calls [`ParameterPanel::on_reset`].

use horizon_core::sp;
use crate::marks::card_title;
use horizon_chat::look::{Edge, hairline};
use gpui::{
    App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
    prelude::*, px,
};
use horizon_choice::{Slider, Switch};
use horizon_core::components::text::web_text;
use horizon_core::components::{Button, ButtonVariant, Card, IconName};
use horizon_core::{ActiveTheme, Size};
use std::rc::Rc;

/// One numeric field (web `ParameterField`).
#[derive(Clone)]
pub struct ParameterField {
    pub id: SharedString,
    pub label: SharedString,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub value: f32,
    pub format: Option<Rc<dyn Fn(f32) -> SharedString>>,
    pub hint: Option<SharedString>,
}

impl ParameterField {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, min: f32, max: f32, step: f32, value: f32) -> Self {
        ParameterField { id: id.into(), label: label.into(), min, max, step, value, format: None, hint: None }
    }

    pub fn format(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.format = Some(Rc::new(format));
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// One switch (web `options[]`).
#[derive(Clone, Debug, PartialEq)]
pub struct ParameterOption {
    pub id: SharedString,
    pub label: SharedString,
    pub checked: bool,
}

impl ParameterOption {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, checked: bool) -> Self {
        ParameterOption { id: id.into(), label: label.into(), checked }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamValue {
    Number(f32),
    Flag(bool),
}

type ChangeHandler = Rc<dyn Fn(&SharedString, ParamValue, &mut Window, &mut App) + 'static>;
type ResetHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

pub struct ParameterPanel {
    id: SharedString,
    title: SharedString,
    fields: Vec<ParameterField>,
    sliders: Vec<Entity<Slider>>,
    options: Vec<ParameterOption>,
    flags: Vec<bool>,
    on_change: Option<ChangeHandler>,
    on_reset: Option<ResetHandler>,
}

impl ParameterPanel {
    pub fn new(
        id: impl Into<SharedString>,
        fields: impl IntoIterator<Item = ParameterField>,
        options: impl IntoIterator<Item = ParameterOption>,
        cx: &mut Context<Self>,
    ) -> Self {
        let options: Vec<ParameterOption> = options.into_iter().collect();
        let mut panel = ParameterPanel {
            id: id.into(),
            title: SharedString::default(),
            fields: Vec::new(),
            sliders: Vec::new(),
            flags: options.iter().map(|o| o.checked).collect(),
            options,
            on_change: None,
            on_reset: None,
        };
        panel.build_sliders(fields.into_iter().collect(), cx);
        panel
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&SharedString, ParamValue, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn on_reset(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reset = Some(Rc::new(handler));
        self
    }

    /// The current value of a field or option.
    pub fn value(&self, id: &str, cx: &App) -> Option<ParamValue> {
        if let Some(ix) = self.fields.iter().position(|f| f.id == id) {
            return self.sliders[ix].read(cx).values().first().copied().map(ParamValue::Number);
        }
        self.options.iter().position(|o| o.id == id).map(|ix| ParamValue::Flag(self.flags[ix]))
    }

    /// New fields from the host (web: a prop change wins over local edits).
    pub fn set_fields(&mut self, fields: impl IntoIterator<Item = ParameterField>, cx: &mut Context<Self>) {
        self.build_sliders(fields.into_iter().collect(), cx);
        cx.notify();
    }

    pub fn set_options(&mut self, options: impl IntoIterator<Item = ParameterOption>, cx: &mut Context<Self>) {
        self.options = options.into_iter().collect();
        self.flags = self.options.iter().map(|o| o.checked).collect();
        cx.notify();
    }

    /// Every field and option back to its base value (web Reset).
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        for (field, slider) in self.fields.iter().zip(&self.sliders) {
            let value = field.value;
            slider.update(cx, |s, cx| s.set_value([value], cx));
        }
        self.flags = self.options.iter().map(|o| o.checked).collect();
        cx.notify();
    }

    fn build_sliders(&mut self, fields: Vec<ParameterField>, cx: &mut Context<Self>) {
        let panel = cx.entity().downgrade();
        self.sliders = fields
            .iter()
            .map(|f| {
                let id = f.id.clone();
                let panel = panel.clone();
                let format = f.format.clone();
                cx.new(|cx| {
                    let slider = Slider::new(cx)
                        .min(f.min)
                        .max(f.max)
                        .step(f.step)
                        .value([f.value])
                        .value_width(80.)
                        .aria_label(f.label.clone())
                        .on_change(move |values, window, cx| {
                            let Some(&v) = values.first() else { return };
                            let handler = panel.upgrade().and_then(|p| p.read(cx).on_change.clone());
                            if let Some(handler) = handler {
                                handler(&id, ParamValue::Number(v), window, cx);
                            }
                        });
                    match format {
                        Some(format) => slider.format(move |v| format(v)),
                        None => slider,
                    }
                })
            })
            .collect();
        self.fields = fields;
    }
}

impl Render for ParameterPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let reset = Button::new(SharedString::from(format!("{}-reset", self.id)), "Reset")
            .variant(ButtonVariant::Ghost)
            .size(Size::Sm)
            .leading(IconName::Undo)
            .on_click(cx.listener(|panel, _, window, cx| {
                panel.reset(cx);
                if let Some(handler) = panel.on_reset.clone() {
                    handler(window, cx);
                }
            }));
        let fields = self.fields.iter().zip(&self.sliders).map(|(f, slider)| {
            div()
                .flex()
                .flex_col()
                .gap(sp(6.))
                .child(
                    div()
                        .flex()
                        .items_end()
                        .justify_between()
                        .gap(sp(12.))
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(t.base.size))
                                .line_height(px(t.base.line_height))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.fg)
                                .child(web_text(f.label.clone())),
                        )
                        .when_some(f.hint.clone(), |this, hint| {
                            this.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(t.sm.size))
                                    .line_height(px(t.sm.line_height))
                                    .text_color(c.fg_muted)
                                    .child(web_text(hint)),
                            )
                        }),
                )
                .child(slider.clone())
        });
        let switches = (!self.options.is_empty()).then(|| {
            let line = c.line;
            div()
                .flex()
                .flex_col()
                .gap(sp(10.))
                // web: pt-3.5
                .pt(sp(14.))
                .shadow(vec![hairline(Edge::Top, line)])
                .children(self.options.iter().enumerate().map(|(ix, o)| {
                    Switch::new(SharedString::from(format!("{}-{}", self.id, o.id)))
                        .size(Size::Sm)
                        .checked(self.flags[ix])
                        .label(o.label.clone())
                        .on_change(cx.listener(move |panel, checked: &bool, window, cx| {
                            panel.flags[ix] = *checked;
                            cx.notify();
                            let id = panel.options[ix].id.clone();
                            if let Some(handler) = panel.on_change.clone() {
                                handler(&id, ParamValue::Flag(*checked), window, cx);
                            }
                        }))
                }))
        });
        Card::new(self.id.clone())
            .child(card_title(IconName::Sliders, c.fg_muted, self.title.clone(), Some(reset.into_any_element()), theme))
            .child(div().flex().flex_col().gap(sp(16.)).children(fields).children(switches))
    }
}
