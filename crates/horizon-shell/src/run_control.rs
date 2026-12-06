//! `RunControl` (web `shell/RunControl.tsx`; GPUIX `shell/RunControl.tsx`): the run configuration chip with its
//! configuration menu, and the run, debug, rerun and stop buttons.
//!
//! Web: `inline-flex items-center gap-1`. The chip is the shared `CHIP`: idle `fg` with `hover:bg-hz-hover`; live
//! statuses take the tone tint (`running` success, `debugging` info, `building` warning) and a 6px tone dot with the
//! ring pulse. The chip opens a `DropdownMenu` with one radio group of the configurations (the current one first if it
//! is not in the list). `building` lays a 2px indeterminate warning bar along the chip's bottom (`inset-x-4`). Then
//! small ghost icon buttons: idle Run and Debug; live Rerun (not while building) and a danger Stop.
//!
//! Value flow: `configuration` + `on_configuration_change` is controlled; without `configuration` the chip keeps its own
//! (keyed state, starting at `default_configuration`, else the first configuration) and still reports changes.
//! Animation: the pulse and the building bar run in isolated views; `.animated(false)` rests both (no frames).

use horizon_core::sp;
use crate::util::{chip, ring_pulse};
use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};
use horizon_core::components::text::exact_line_with;
use horizon_core::components::{Icon, IconButton, IconName};
use horizon_core::infra::menu::MenuItem;
use horizon_core::{ActiveTheme, Size, Tone, interaction};
use horizon_feedback::{ProgressBar, ProgressSize, ProgressTone};
use horizon_overlays::DropdownMenu;
use std::rc::Rc;

/// What the configuration is doing (web `RunStatus`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RunStatus {
    #[default]
    Idle,
    Running,
    Debugging,
    Building,
}

impl RunStatus {
    pub fn tone(self) -> Option<Tone> {
        match self {
            RunStatus::Idle => None,
            RunStatus::Running => Some(Tone::Success),
            RunStatus::Debugging => Some(Tone::Info),
            RunStatus::Building => Some(Tone::Warning),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            RunStatus::Idle => "idle",
            RunStatus::Running => "running",
            RunStatus::Debugging => "debugging",
            RunStatus::Building => "building",
        }
    }
}

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type ConfigChange = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct RunControl {
    id: ElementId,
    configurations: Vec<SharedString>,
    configuration: Option<SharedString>,
    default_configuration: Option<SharedString>,
    on_configuration_change: Option<ConfigChange>,
    status: RunStatus,
    on_run: Option<Handler>,
    on_debug: Option<Handler>,
    on_stop: Option<Handler>,
    animated: bool,
}

impl RunControl {
    pub fn new(id: impl Into<ElementId>) -> Self {
        RunControl {
            id: id.into(),
            configurations: Vec::new(),
            configuration: None,
            default_configuration: None,
            on_configuration_change: None,
            status: RunStatus::Idle,
            on_run: None,
            on_debug: None,
            on_stop: None,
            animated: true,
        }
    }

    pub fn configurations<S: Into<SharedString>>(mut self, configurations: impl IntoIterator<Item = S>) -> Self {
        self.configurations = configurations.into_iter().map(Into::into).collect();
        self
    }

    /// Controlled selection.
    pub fn configuration(mut self, configuration: impl Into<SharedString>) -> Self {
        self.configuration = Some(configuration.into());
        self
    }

    /// Uncontrolled start; default the first configuration.
    pub fn default_configuration(mut self, configuration: impl Into<SharedString>) -> Self {
        self.default_configuration = Some(configuration.into());
        self
    }

    pub fn on_configuration_change(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_configuration_change = Some(Rc::new(f));
        self
    }

    pub fn status(mut self, status: RunStatus) -> Self {
        self.status = status;
        self
    }

    /// Run (idle) and Rerun (live).
    pub fn on_run(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_run = Some(Rc::new(f));
        self
    }

    pub fn on_debug(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_debug = Some(Rc::new(f));
        self
    }

    pub fn on_stop(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(f));
        self
    }

    /// `false`: the status pulse and the building bar rest (no frames). Default true.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

fn part(id: &ElementId, name: &'static str) -> ElementId {
    (id.clone(), name).into()
}

fn button(id: ElementId, icon: IconName, label: &'static str, handler: Option<Handler>) -> IconButton {
    let button = IconButton::new(id, icon).label(label).size(Size::Sm);
    match handler {
        Some(handler) => button.on_click(move |event, window, cx| handler(event, window, cx)),
        None => button,
    }
}

impl RenderOnce for RunControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let RunControl {
            id, configurations, configuration, default_configuration, on_configuration_change, status, on_run,
            on_debug, on_stop, animated,
        } = self;
        let start = default_configuration.clone().or_else(|| configurations.first().cloned()).unwrap_or_default();
        let state = window.use_keyed_state(part(&id, "configuration"), cx, move |_, _| start);
        let controlled = configuration.is_some();
        let current = configuration.unwrap_or_else(|| state.read(cx).clone());
        let mut all = configurations;
        if !current.is_empty() && !all.contains(&current) {
            all.insert(0, current.clone());
        }
        let select = {
            let state = state.clone();
            move |next: SharedString, window: &mut Window, cx: &mut App| {
                if !controlled {
                    state.update(cx, |value, cx| {
                        *value = next.clone();
                        cx.notify();
                    });
                }
                if let Some(f) = &on_configuration_change {
                    f(&next, window, cx);
                }
            }
        };
        let items = vec![
            MenuItem::radio("configurations", current.clone(), all.iter().map(|c| (c.clone(), c.clone())))
                .on_value_change(select),
        ];

        let tone = status.tone();
        let chip_id = part(&id, "chip");
        let focus = interaction::focus(&chip_id, window, cx);
        let base_size = cx.theme().text.base.size;
        let label = exact_line_with(current.clone(), base_size, None, Some(gpui::FontWeight::MEDIUM), window);
        let pulse = tone.and_then(|tone| {
            let hue = tone.colors(cx.theme()).hue;
            ring_pulse(part(&id, "pulse"), animated, hue, 3., window, cx)
        });
        let theme = cx.theme();
        let c = theme.color;
        let (bg, fg) = match tone {
            Some(tone) => {
                let colors = tone.colors(theme);
                (Some(colors.tint), colors.tint_fg)
            }
            None => (None, c.fg),
        };
        let dot = tone.map(|tone| {
            let colors = tone.colors(theme);
            div().relative().flex_none().size(sp(6.)).rounded_full().bg(colors.fill).children(pulse)
        });
        let live = tone.is_some();
        let chip_el = chip(cx)
            .id(chip_id)
            .track_focus(&focus.handle)
            .cursor_pointer()
            .text_color(fg)
            .when_some(bg, |this, bg| this.bg(bg))
            .when(!live, |this| this.hover(move |s| s.bg(c.hover)))
            .children(dot)
            .child(label)
            .child(Icon::new(IconName::ChevronDown).size(sp(14.)).color(c.fg_subtle))
            .when(focus.visible, |this| this.child(interaction::focus_ring(14., c.focus_ring)));
        let menu = DropdownMenu::new(part(&id, "menu"), items).trigger_with(move |toggle| {
            chip_el.on_click(move |event: &ClickEvent, window, cx| toggle.toggle(event.is_keyboard(), window, cx))
        });
        let building = (status == RunStatus::Building).then(|| {
            div().absolute().left(px(16.)).right(px(16.)).bottom_0().child(
                ProgressBar::new(part(&id, "building"))
                    .indeterminate(true)
                    .size(ProgressSize::Xs)
                    .tone(ProgressTone::Warning)
                    .show_value(false)
                    .animated(animated)
                    .w_full(),
            )
        });
        let buttons = if live {
            let danger = c.danger;
            vec![
                (status != RunStatus::Building)
                    .then(|| button(part(&id, "rerun"), IconName::Rerun, "Rerun", on_run).into_any_element()),
                Some(button(part(&id, "stop"), IconName::Stop, "Stop", on_stop).text_color(danger).into_any_element()),
            ]
        } else {
            vec![
                Some(button(part(&id, "run"), IconName::Play, "Run", on_run).into_any_element()),
                Some(button(part(&id, "debug"), IconName::Debug, "Debug", on_debug).into_any_element()),
            ]
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(4.))
            // The web's status live region: an empty in-flow span, so the row starts with one 4px gap.
            .child(div())
            .child(div().relative().flex().flex_none().child(menu).children(building))
            .children(buttons.into_iter().flatten())
    }
}
