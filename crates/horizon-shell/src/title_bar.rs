//! `TitleBar` (web `shell/TitleBar.tsx`; GPUIX `shell/TitleBar.tsx`): the window title bar on the canvas: platform
//! controls, project and branch chips, a run widget and a row of keys.
//!
//! Web: `flex h-11 shrink-0 select-none items-center gap-1.5 px-3 text-hz-base text-hz-fg`. On `mac` the traffic
//! lights come first (`mr-3 gap-2`, 12px dots in fixed hues: no theme token represents them); on `windows` and `linux`
//! the window buttons come last (`ml-1`, small ghost icon buttons). The project chip (`CHIP hover:bg-hz-hover`) shows
//! an 18px `cat-2` initials square (9px semibold `on-fill`), the name and a `fg-subtle` up-down chevron; the branch chip
//! is `fg-muted` with a branch icon. A spacer, the run widget, then a bare row (`gap-1`, no tray: 1.1 keeps trays for
//! toolbars floating over content, not chrome) of small round ghost keys: an optional danger Stop key and a 16px groove,
//! Ask Apollo (ai), Search and Settings, or the caller's
//! `actions`. `ai_active`: the Apollo key shows pressed with a live AI dot inside a glow wrapper
//! (`shadow-hz-ai-glow`) and a ring pulse over it (isolated view; none under reduced motion or `.animated(false)`).

use horizon_core::sp;
use crate::util::{chip, groove, ring_pulse};
use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Refineable, RenderOnce, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, point,
    prelude::*, px,
};
use horizon_actions::{Key, KeyLive, KeyLook, KeyShape, KeySize, KeyTone};
use horizon_core::color::Oklch;
use horizon_core::components::text::exact_line_with;
use horizon_core::components::{Icon, IconButton, IconName};
use horizon_core::{ActiveTheme, ControlState, Size, ThemeName, interaction};
use horizon_data::initials;
use std::rc::Rc;

/// Window chrome flavour (web `platform`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Platform {
    #[default]
    Mac,
    Windows,
    Linux,
}

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct TitleBar {
    id: ElementId,
    project: Option<SharedString>,
    branch: Option<SharedString>,
    run_widget: Option<AnyElement>,
    actions: Option<Vec<AnyElement>>,
    platform: Platform,
    ai_active: bool,
    animated: bool,
    on_search: Option<Handler>,
    on_settings: Option<Handler>,
    on_ask_apollo: Option<Handler>,
    on_stop: Option<Handler>,
    on_project_click: Option<Handler>,
    on_branch_click: Option<Handler>,
    style: StyleRefinement,
}

impl TitleBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        TitleBar {
            id: id.into(),
            project: None,
            branch: None,
            run_widget: None,
            actions: None,
            platform: Platform::Mac,
            ai_active: false,
            animated: true,
            on_search: None,
            on_settings: None,
            on_ask_apollo: None,
            on_stop: None,
            on_project_click: None,
            on_branch_click: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn project(mut self, project: impl Into<SharedString>) -> Self {
        self.project = Some(project.into());
        self
    }

    pub fn branch(mut self, branch: impl Into<SharedString>) -> Self {
        self.branch = Some(branch.into());
        self
    }

    /// Before the key tray (a `RunControl`).
    pub fn run_widget(mut self, widget: impl IntoElement) -> Self {
        self.run_widget = Some(widget.into_any_element());
        self
    }

    /// Replaces the default keys (Ask Apollo, Search, Settings) inside the tray.
    pub fn actions<E: IntoElement>(mut self, actions: impl IntoIterator<Item = E>) -> Self {
        self.actions = Some(actions.into_iter().map(IntoElement::into_any_element).collect());
        self
    }

    pub fn platform(mut self, platform: Platform) -> Self {
        self.platform = platform;
        self
    }

    /// The agent is working: the Apollo key glows, pulses and shows a live dot.
    pub fn ai_active(mut self, active: bool) -> Self {
        self.ai_active = active;
        self
    }

    /// `false`: the Apollo pulse and live dot rest (no frames). Default true.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn on_search(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_search = Some(Rc::new(f));
        self
    }

    pub fn on_settings(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_settings = Some(Rc::new(f));
        self
    }

    pub fn on_ask_apollo(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_ask_apollo = Some(Rc::new(f));
        self
    }

    /// Shows the danger Stop key at the start of the tray (stop everything).
    pub fn on_stop(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(f));
        self
    }

    pub fn on_project_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_project_click = Some(Rc::new(f));
        self
    }

    pub fn on_branch_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_branch_click = Some(Rc::new(f));
        self
    }
}

impl Styled for TitleBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn part(id: &ElementId, name: &'static str) -> ElementId {
    (id.clone(), name).into()
}

/// A title-bar key: a round ghost sitting straight on the title bar (1.1: docked chrome gets no tray).
fn key(id: ElementId, icon: IconName, label: &'static str, handler: Option<Handler>) -> Key {
    let key = Key::new(id, icon).label(label).size(KeySize::Sm).shape(KeyShape::Round).look(KeyLook::Ghost);
    match handler {
        Some(handler) => key.on_click(move |event, window, cx| handler(event, window, cx)),
        None => key,
    }
}

/// The traffic-light hues (web `LIGHTS`).
const LIGHTS: [Oklch; 3] = [
    Oklch { l: 0.68, c: 0.2, h: 25., a: 1. },
    Oklch { l: 0.80, c: 0.16, h: 80., a: 1. },
    Oklch { l: 0.72, c: 0.17, h: 150., a: 1. },
];

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let TitleBar {
            id, project, branch, run_widget, actions, platform, ai_active, animated, on_search, on_settings,
            on_ask_apollo, on_stop, on_project_click, on_branch_click, style,
        } = self;
        let (base, sans) = {
            let theme = cx.theme();
            (theme.text.base, theme.font.sans.clone())
        };

        // Chips: focus first (needs `&mut App`), labels at their exact advance.
        let project_chip = project.map(|project| {
            let chip_id = part(&id, "project");
            let focus = interaction::focus(&chip_id, window, cx);
            let label = exact_line_with(project.clone(), base.size, None, Some(FontWeight::MEDIUM), window);
            let mono = exact_line_with(initials(&project).into(), 9., Some(sans.clone()), Some(FontWeight::SEMIBOLD), window);
            let c = cx.theme().color;
            let radius = cx.theme().radius.chip;
            let hover = c.hover;
            chip(cx)
                .id(chip_id)
                .track_focus(&focus.handle)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(sp(18.))
                        .rounded(px(radius))
                        .bg(c.cat_2)
                        .text_color(c.on_fill)
                        .text_size(px(9.))
                        .line_height(px(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(mono),
                )
                .child(label)
                .child(Icon::new(IconName::ChevronsUpDown).size(sp(14.)).color(c.fg_subtle))
                .when(focus.visible, |this| this.child(interaction::focus_ring(14., c.focus_ring)))
                .when_some(on_project_click, |this, f| this.on_click(move |e, w, cx| f(e, w, cx)))
        });
        let branch_chip = branch.map(|branch| {
            let chip_id = part(&id, "branch");
            let focus = interaction::focus(&chip_id, window, cx);
            let label = exact_line_with(branch, base.size, None, Some(FontWeight::MEDIUM), window);
            let c = cx.theme().color;
            let hover = c.hover;
            chip(cx)
                .id(chip_id)
                .track_focus(&focus.handle)
                .cursor_pointer()
                .text_color(c.fg_muted)
                .hover(move |s| s.bg(hover))
                .child(Icon::new(IconName::GitBranch).size(sp(14.)))
                .child(label)
                .when(focus.visible, |this| this.child(interaction::focus_ring(14., c.focus_ring)))
                .when_some(on_branch_click, |this, f| this.on_click(move |e, w, cx| f(e, w, cx)))
        });

        let keys: Vec<AnyElement> = match actions {
            Some(actions) => actions,
            None => {
                let mut keys = Vec::new();
                if let Some(stop) = on_stop {
                    keys.push(key(part(&id, "stop-all"), IconName::Stop, "Stop all", Some(stop)).tone(KeyTone::Danger).into_any_element());
                    keys.push(groove(16., cx).into_any_element());
                }
                let theme = cx.theme();
                let (ai, radius) = (theme.color.ai_2, theme.radius.key);
                let ai_oklch = theme.oklch.ai_2;
                let dark = theme.name == ThemeName::Dark;
                let pulse = ring_pulse(part(&id, "apollo-pulse"), ai_active && animated, ai, radius, window, cx);
                let apollo = key(
                    part(&id, "apollo"),
                    IconName::Sparkles,
                    if ai_active { "Ask Apollo, working" } else { "Ask Apollo" },
                    on_ask_apollo,
                )
                .tone(KeyTone::Ai)
                .when(ai_active, |key| key.state(ControlState::Pressed).live(KeyLive::Ai));
                let glow = ai_active.then(|| {
                    // `--hz-shadow-ai-glow`: a 1px ai-2 ring and a wide ai-2 bloom.
                    let mix = |a: f32| -> gpui::Hsla { Oklch { a: ai_oklch.a * a, ..ai_oklch }.into() };
                    let (ring, bloom, blur) = if dark { (0.45, 0.26, 26.) } else { (0.35, 0.2, 22.) };
                    vec![
                        BoxShadow { color: mix(ring), offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(1.), inset: false },
                        BoxShadow { color: mix(bloom), offset: point(px(0.), px(0.)), blur_radius: px(blur), spread_radius: px(0.), inset: false },
                    ]
                });
                keys.push(
                    div()
                        .relative()
                        .flex()
                        .flex_none()
                        .rounded(px(radius))
                        .when_some(glow, |this, glow| this.shadow(glow))
                        .child(apollo)
                        .children(pulse)
                        .into_any_element(),
                );
                keys.push(key(part(&id, "search"), IconName::Search, "Search", on_search).into_any_element());
                keys.push(key(part(&id, "settings"), IconName::Settings, "Settings", on_settings).into_any_element());
                keys
            }
        };

        let theme = cx.theme();
        let c = theme.color;
        let lights = (platform == Platform::Mac).then(|| {
            div()
                .flex()
                .flex_none()
                .gap(sp(8.))
                .mr(sp(12.))
                .children(LIGHTS.map(|hue| div().size(sp(12.)).rounded_full().bg(gpui::Hsla::from(hue))))
        });
        let window_buttons = (platform != Platform::Mac).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .ml(sp(4.))
                .child(IconButton::new(part(&id, "minimize"), IconName::WindowMinimize).label("Minimize window").size(Size::Sm))
                .child(IconButton::new(part(&id, "maximize"), IconName::WindowMaximize).label("Maximize window").size(Size::Sm))
                .child(IconButton::new(part(&id, "close"), IconName::WindowClose).label("Close window").size(Size::Sm))
        });
        // `w_full`: the bar fills its slot's width, so the spacer pushes the run widget and keys to the right edge
        // (a cached slot lays its root out against the available width; without a width it shrinks to its content).
        let mut root = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(6.))
            .w_full()
            .h(sp(44.))
            .px(sp(12.))
            .text_size(px(base.size))
            .line_height(px(base.line_height))
            .text_color(c.fg);
        root.style().refine(&style);
        root.children(lights)
            .children(project_chip)
            .children(branch_chip)
            .child(div().flex_1())
            .children(run_widget)
            .child(div().flex().items_center().gap(sp(4.)).children(keys))
            .children(window_buttons)
    }
}
