//! `Card`: a surface that groups related content (web `components/data/Card.tsx`, GPUIX `data/Card.tsx`).
//!
//! Layout as the web: a column with 12px gaps; an optional title row (title + description on the left, actions on
//! the right); the children; an optional footer under a hairline. Elevation 0 is the hairline ring on `surface`,
//! 1..4 are `shadow-hz-1..4` on `surface / surface / raised / overlay / dialog`.
//!
//! Interactive cards (web `interactive`): pointer cursor, hover paints one elevation up (shadows only, the fill stays,
//! nothing moves: the web's `-translate-y-px` lift is dropped by design, PORTING.md "hover never moves anything"),
//! pressed fades to 0.9, Enter/Space click when focused, a focus ring when focused from the keyboard. Disabled
//! interactive cards fade to 0.45 as one layer and take no clicks.

use crate::color::Oklch;
use crate::components::text::{Text, TextSize};
use crate::surface::Surface;
use crate::theme::{ActiveTheme, Theme};
use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, CursorStyle, Div, ElementId, FocusHandle, FontWeight, IntoElement,
    MouseButton, ParentElement, Refineable, RenderOnce, SharedString, Stateful, StyleRefinement, Styled, Window, div,
    point, prelude::*, px,
};
use smallvec::SmallVec;

/// Inner padding: web `none | sm | md | lg` = 0 / 12 / 16 / 24 px.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CardPadding {
    None,
    Sm,
    #[default]
    Md,
    Lg,
}

impl CardPadding {
    pub fn px(self) -> f32 {
        match self {
            CardPadding::None => 0.,
            CardPadding::Sm => 12.,
            CardPadding::Md => 16.,
            CardPadding::Lg => 24.,
        }
    }
}

/// A static interaction look for mocks and docs (web `state`, `ControlState`). Interactive cards only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CardState {
    /// One elevation up (shadows only; the web's 1px lift is dropped: hover never moves anything).
    Hover,
    /// Opacity 0.9.
    Pressed,
    /// The focus ring.
    Focused,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

pub struct Card {
    id: ElementId,
    elevation: u8,
    padding: CardPadding,
    title: Option<SharedString>,
    description: Option<SharedString>,
    actions: Option<AnyElement>,
    footer: Option<AnyElement>,
    interactive: bool,
    disabled: bool,
    state: Option<CardState>,
    on_click: Option<ClickHandler>,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 2]>,
}

impl Card {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Card {
            id: id.into(),
            elevation: 1,
            padding: CardPadding::Md,
            title: None,
            description: None,
            actions: None,
            footer: None,
            interactive: false,
            disabled: false,
            state: None,
            on_click: None,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    /// Shadow level 0..=4 (0: hairline ring only). Default 1.
    pub fn elevation(mut self, elevation: u8) -> Self {
        assert!(elevation <= 4, "card elevation {elevation} out of range 0..=4");
        self.elevation = elevation;
        self
    }

    pub fn padding(mut self, padding: CardPadding) -> Self {
        self.padding = padding;
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Right side of the title row (buttons). A click there does not activate an interactive card.
    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_any_element());
        self
    }

    /// Under a hairline at the bottom, in `text-sm` `fg-muted`.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Disables an interactive card (web `disabled`): faded 0.45, not-allowed cursor, no clicks, not focusable.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Renders a hover, pressed or focused look statically (web `state`). Interactive, enabled cards only.
    pub fn state(mut self, state: CardState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl IntoElement for Card {
    type Element = gpui::ViewElement<Self>;

    #[track_caller]
    fn into_element(self) -> Self::Element {
        gpui::ViewElement::new(self)
    }
}

/// The card fill for `elevation` (web `SURFACE`).
fn fill(theme: &Theme, elevation: u8) -> Oklch {
    let c = &theme.oklch;
    [c.surface, c.surface, c.raised, c.overlay, c.dialog][elevation as usize]
}

impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Card {
            id, elevation, padding, title, description, actions, footer, interactive, disabled, state, on_click, style,
            children,
        } = self;
        let live = interactive && !disabled;
        let state = state.filter(|_| live);

        // Focus lives in element state keyed by the card id, created once. Focus changes refresh the window
        // (gpui `Window::focus`), so reading the state here is current.
        let focus: Option<FocusHandle> = live.then(|| {
            window.use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true)).read(cx).clone()
        });
        let focus_visible = state == Some(CardState::Focused)
            || focus.as_ref().is_some_and(|f| f.is_focused(window) && window.last_input_was_keyboard());

        let theme = cx.theme();
        let c = &theme.color;
        let hover_depth = live.then(|| theme.depth.elevation_on((elevation + 1).min(4) as usize, fill(theme, elevation)));
        let depth = match (&hover_depth, state) {
            (Some(hover), Some(CardState::Hover)) => hover.clone(),
            _ => theme.depth.elevation[elevation as usize].clone(),
        };
        let pad = padding.px();

        let mut base: Stateful<Div> = div().id(id).flex().flex_col().gap(px(12.)).p(px(pad)).text_color(c.fg);
        base.style().refine(&style);
        let base = base
            .when_some(focus.as_ref(), |this, focus| this.track_focus(focus))
            .when(live, |this| this.cursor(CursorStyle::PointingHand).active(|style| style.opacity(0.9)))
            .when(state == Some(CardState::Pressed), |this| this.opacity(0.9))
            .when(interactive && disabled, |this| this.cursor(CursorStyle::OperationNotAllowed))
            .when_some(on_click.filter(|_| live), |this, handler| this.on_click(handler));

        let header = (title.is_some() || description.is_some() || actions.is_some()).then(|| {
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .when_some(title, |this, title| {
                            this.child(Text::new(title).size(TextSize::Md).weight(FontWeight::SEMIBOLD).truncate())
                        })
                        .when_some(description, |this, description| {
                            this.child(Text::new(description).size(TextSize::Sm).color(c.fg_muted).truncate())
                        }),
                )
                .when_some(actions, |this, actions| {
                    // A press on an action stops there, so it never becomes a click on an interactive card.
                    this.child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(4.))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(actions),
                    )
                })
        });

        let footer = footer.map(|footer| {
            let side = if padding == CardPadding::None { 16. } else { pad };
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .mt(px(4.))
                .mx(px(-pad))
                .px(px(side))
                .pt(px(if padding == CardPadding::Lg { 16. } else { 12. }))
                .when(padding == CardPadding::None, |this| this.pb(px(16.)))
                // `hz-hairline-t`: CSS `inset 0 1px 0 line`, the same inset shadow here; takes no layout.
                .shadow(vec![BoxShadow {
                    color: c.line,
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(0.),
                    spread_radius: px(0.),
                    inset: true,
                }])
                .text_size(px(theme.text.sm.size))
                .line_height(px(theme.text.sm.line_height))
                .text_color(c.fg_muted)
                .child(footer)
        });

        let focus_ring = focus_visible.then_some(c.focus_ring);
        let faded = (interactive && disabled).then_some(0.45);

        let surface = Surface::on(base, depth, theme.radius.card).focus_ring(focus_ring).faded(faded);
        let surface = match hover_depth {
            Some(hover) => surface.hover_depth(&hover),
            None => surface,
        };
        surface.children(header).children(children).children(footer)
    }
}
