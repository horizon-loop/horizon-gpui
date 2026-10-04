//! Web preview stories `ColorSwatchPicker/*` (`horizon-ui/.design-sync/previews/ColorSwatchPicker.tsx`).
//! The web stories are uncontrolled (`defaultValue`); here each picker renders that value. `InFormField` needs
//! `horizon-fields` (`FormField`), so it exists only with the `fields` feature.

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_choice::prelude::*;
use horizon_core::prelude::*;

/// Web: `display: flex; flex-direction: column; gap: 16; padding: 16; width: 340`.
fn col() -> Div {
    div().flex().flex_col().gap(px(16.)).p(px(16.)).w(px(340.))
}

fn picker(id: &'static str, label: &'static str, value: CatColor) -> ColorSwatchPicker {
    ColorSwatchPicker::new(id).aria_label(label).value(Some(value))
}

pub const DEFAULT: Story = Story {
    component: "ColorSwatchPicker",
    story: "Default",
    width: 340.,
    height: 52.,
    build: |_, _| element_fn(|_, _| col().child(picker("label", "Label colour", CatColor::Cat3))),
};

pub const STATES: Story = Story {
    component: "ColorSwatchPicker",
    story: "States",
    width: 340.,
    height: 124.,
    build: |_, _| {
        element_fn(|_, _| {
            col()
                .child(picker("focused", "Colour focused", CatColor::Cat5).state(ControlState::Focused))
                .child(picker("hover", "Colour hover", CatColor::Cat6).state(ControlState::Hover))
                .child(picker("disabled", "Colour disabled", CatColor::Cat1).disabled(true))
        })
    },
};

#[cfg(feature = "fields")]
pub const IN_FORM_FIELD: Story = Story {
    component: "ColorSwatchPicker",
    story: "InFormField",
    width: 340.,
    height: 148.,
    build: |_, _| {
        use horizon_fields::prelude::*;
        element_fn(|_, _| {
            col()
                .child(
                    FormField::new()
                        .label("Project colour")
                        .hint("Used for the window accent and run configurations")
                        .child(picker("project", "Project colour", CatColor::Cat1)),
                )
                .child(
                    FormField::new().label("Limited palette").child(
                        picker("limited", "Limited palette", CatColor::Cat4).colors([
                            CatColor::Cat1,
                            CatColor::Cat4,
                            CatColor::Cat6,
                            CatColor::Cat8,
                        ]),
                    ),
                )
        })
    },
};

/// The web story paints its own dark canvas; compare it with `--theme dark` only.
pub const DARK_THEME: Story = Story {
    component: "ColorSwatchPicker",
    story: "DarkTheme",
    width: 340.,
    height: 124.,
    build: |_, _| {
        element_fn(|_, cx| {
            col()
                .bg(cx.theme().color.canvas)
                .child(picker("label", "Label colour", CatColor::Cat3))
                .child(picker("focused", "Colour focused", CatColor::Cat5).state(ControlState::Focused))
                .child(picker("disabled", "Colour disabled", CatColor::Cat1).disabled(true))
        })
    },
};
