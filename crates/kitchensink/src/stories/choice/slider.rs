//! Web preview stories `Slider/*` (`horizon-ui/.design-sync/previews/Slider.tsx`). Sliders are
//! entities: each story creates them once in `build`.

use crate::registry::{Story, element_fn};
use gpui::{App, AppContext, Div, Entity, ParentElement, SharedString, Styled, div, px};
use horizon_choice::prelude::*;
use horizon_core::prelude::*;

/// Web: `display: flex; flex-direction: column; gap: 24; padding: 16; width: 340`.
fn col() -> Div {
    div().flex().flex_col().gap(px(24.)).p(px(16.)).w(px(340.))
}

/// Web `int`: whole numbers.
fn int(v: f32) -> SharedString {
    format!("{v:.0}").into()
}

fn temperature(cx: &mut App) -> Entity<Slider> {
    cx.new(|cx| Slider::new(cx).aria_label("Temperature").value([0.7]))
}

fn context_budget(cx: &mut App) -> Entity<Slider> {
    cx.new(|cx| Slider::new(cx).aria_label("Context budget").tone(SliderTone::Ai).value([1.2]))
}

fn coverage(cx: &mut App) -> Entity<Slider> {
    cx.new(|cx| Slider::new(cx).aria_label("Coverage range").value([20., 80.]).min(0.).max(100.).step(1.).format(int))
}

pub const DEFAULT: Story = Story {
    component: "Slider",
    story: "Default",
    width: 340.,
    height: 88.,
    build: |_, cx| {
        let sliders = [temperature(cx), context_budget(cx)];
        element_fn(move |_, _| col().children(sliders.iter().cloned()))
    },
};

pub const RANGE_AND_MARKS: Story = Story {
    component: "Slider",
    story: "RangeAndMarks",
    width: 340.,
    height: 88.,
    build: |_, cx| {
        let steps = cx.new(|cx| {
            Slider::new(cx)
                .aria_label("Steps")
                .value([50.])
                .min(0.)
                .max(100.)
                .step(25.)
                .marks([0., 25., 50., 75., 100.])
                .format(int)
        });
        let sliders = [coverage(cx), steps];
        element_fn(move |_, _| col().children(sliders.iter().cloned()))
    },
};

pub const STATES: Story = Story {
    component: "Slider",
    story: "States",
    width: 340.,
    height: 112.,
    build: |_, cx| {
        let pressed = cx.new(|cx| Slider::new(cx).aria_label("Pressed").state(ControlState::Pressed).value([1.0]));
        let disabled = cx.new(|cx| Slider::new(cx).aria_label("Disabled").disabled(true).value([0.4]));
        element_fn(move |_, _| col().child(div().pt(px(24.)).child(pressed.clone())).child(disabled.clone()))
    },
};

/// The web story paints its own dark canvas; compare it with `--theme dark` only.
pub const DARK_THEME: Story = Story {
    component: "Slider",
    story: "DarkTheme",
    width: 340.,
    height: 128.,
    build: |_, cx| {
        let sliders = [temperature(cx), context_budget(cx), coverage(cx)];
        element_fn(move |_, cx| col().bg(cx.theme().color.canvas).children(sliders.iter().cloned()))
    },
};
