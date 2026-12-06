//! `FormField`: label, hint and validation message around a control (web `inputs/FormField.tsx`, GPUIX
//! `inputs/FormField.tsx`).
//!
//! GPUI has no element-scoped context, so the web's `useFormField` wiring becomes explicit: pass the same
//! [`Validation`] to the control inside (`TextField::validation`, `Select::validation`, ..).

use horizon_core::sp;
use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, Refineable, RenderOnce, SharedString, StyleRefinement,
    Styled, Window, div, prelude::FluentBuilder, px,
};
use horizon_core::ActiveTheme;
use horizon_core::components::{Icon, IconName, Text, TextSize};
use horizon_core::infra::field::Validation;

/// Label beside (`Horizontal`, a 144px column) or above (`Vertical`) the control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FormFieldOrientation {
    #[default]
    Vertical,
    Horizontal,
}

/// Label, hint and validation message around an input.
///
/// ```ignore
/// FormField::new()
///     .label("Branch name")
///     .message("A branch with this name already exists")
///     .validation(Validation::Error)
///     .required(true)
///     .child(field.clone()) // a TextField created with `.validation(Validation::Error)`
/// ```
#[derive(IntoElement)]
pub struct FormField {
    label: Option<SharedString>,
    hint: Option<SharedString>,
    message: Option<SharedString>,
    validation: Validation,
    required: bool,
    orientation: FormFieldOrientation,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Default for FormField {
    fn default() -> Self {
        Self::new()
    }
}

impl FormField {
    pub fn new() -> Self {
        FormField {
            label: None,
            hint: None,
            message: None,
            validation: Validation::None,
            required: false,
            orientation: FormFieldOrientation::Vertical,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// `text-sm font-medium fg`.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// `text-xs fg-subtle`, under the label (or under the control without a label).
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Under the control, in the validation's colour with its icon (`fg-muted`, no icon, without validation).
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Colours the message; pass the same value to the control for its ring.
    pub fn validation(mut self, validation: Validation) -> Self {
        self.validation = validation;
        self
    }

    /// A danger `*` after the label.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn orientation(mut self, orientation: FormFieldOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn horizontal(self) -> Self {
        self.orientation(FormFieldOrientation::Horizontal)
    }
}

impl ParentElement for FormField {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for FormField {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for FormField {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.color;
        let horizontal = self.orientation == FormFieldOrientation::Horizontal;
        let (message_color, icon) = match self.validation {
            Validation::None => (c.fg_muted, None),
            Validation::Error => (c.danger_fg, Some(IconName::Error)),
            Validation::Warning => (c.warning_fg, Some(IconName::Warning)),
            Validation::Success => (c.success_fg, Some(IconName::Success)),
        };
        let subtle = c.fg_subtle;
        let danger = c.danger;
        let fg = c.fg;
        let hint = |text: SharedString| Text::new(text).size(TextSize::Xs).color(subtle);
        let has_label = self.label.is_some();

        let label = self.label.map(|label| {
            div()
                .flex()
                .flex_col()
                .gap(sp(2.))
                .when(horizontal, |this| this.w(sp(144.)).flex_none().pt(sp(8.)))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .child(Text::new(label).size(TextSize::Sm).weight(FontWeight::MEDIUM).color(fg))
                        .when(self.required, |this| {
                            this.child(div().ml(sp(2.)).child(Text::new("*").size(TextSize::Sm).color(danger)))
                        }),
                )
                .when_some(self.hint.clone(), |this, text| this.child(hint(text)))
        });

        let message = self.message.map(|message| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(sp(4.))
                .when_some(icon, |this, icon| {
                    this.child(div().flex_none().child(Icon::new(icon).size(sp(12.)).color(message_color)))
                })
                .child(Text::new(message).size(TextSize::Xs).color(message_color))
        });

        let mut root = div().flex().min_w_0().map(|this| {
            if horizontal { this.flex_row().items_start().gap(sp(12.)) } else { this.flex_col().gap(sp(6.)) }
        });
        root.style().refine(&self.style);
        root.children(label).child(
            div()
                .flex()
                .flex_col()
                .gap(sp(6.))
                .min_w_0()
                .flex_1()
                .when(horizontal, |this| this.flex_basis(px(0.)))
                .children(self.children)
                .when(!has_label, |this| this.children(self.hint.map(hint)))
                .children(message),
        )
    }
}
