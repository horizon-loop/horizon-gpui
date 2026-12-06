//! `Button` and `IconButton` (web `actions/Button.tsx`, `actions/IconButton.tsx`; GPUIX `actions/Button.tsx`).
//!
//! **The reference stateless component** (`skills/horizon-gpui/references/components.md` walks through it): a
//! `RenderOnce` value built with web-prop builders, a stable `ElementId`, theme colours resolved in `render`, hover
//! and press as GPUI element styles (`.hover`, `.active`, Surface washes) so no view state is kept, keyboard focus
//! and activation from [`crate::interaction::focus`], static [`ControlState`] looks for mocks, and the one animated
//! part (loading shimmer, spinner) isolated in small cached views.
//!
//! Web look: a pill (`rounded-full`) of `h-hz-control-{sm,md,lg}` (26/30/36), `px-3 / px-3.5 / px-[18px]`, gap 6,
//! medium weight, `text-hz-sm / base / md`, icons 14/16/16. Variants: `secondary` is the keycap (hover tints, press
//! sinks 1px onto `key-down`); `primary` the ink fill (hover 90%, press 80% opacity); `accent`/`danger` fills
//! (hover/press darken 5/10%); `ai` the AI gradient with its glow (hover lightens 10%, press darkens 5%); `soft`
//! (`hover-2` → `pressed`) and `ghost` (clear → `hover` → `pressed`, muted text → `fg`). Disabled fades to 45% as one
//! layer. Not ported: the web's `active:scale-[0.97]` (GPUI has no element transforms; the press look is the fill
//! change).

use crate::sp;
use crate::components::icon::{Icon, IconName};
use crate::components::spinner::Spinner;
use crate::components::text::exact_line_with;
use crate::depth::Depth;
use crate::interaction::{self, ControlState};
use crate::motion;
use crate::size::Size;
use crate::surface::{Surface, round_corners};
use crate::theme::{ActiveTheme, Theme};
use crate::color::{BLACK, WHITE, alpha};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Corners, CursorStyle, Div, ElementId, FontWeight, Hsla,
    IntoElement, ParentElement, Refineable, Render, RenderOnce, SharedString, Stateful, StyleRefinement, Styled, Window,
    div, linear_color_stop, linear_gradient, prelude::*, px, relative,
};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    Primary,
    Accent,
    /// The keycap; the default.
    #[default]
    Secondary,
    Soft,
    Ghost,
    Danger,
    /// Reserved for actions that invoke an AI.
    Ai,
}

impl ButtonVariant {
    pub const ALL: [ButtonVariant; 7] = [
        ButtonVariant::Primary,
        ButtonVariant::Accent,
        ButtonVariant::Secondary,
        ButtonVariant::Soft,
        ButtonVariant::Ghost,
        ButtonVariant::Danger,
        ButtonVariant::Ai,
    ];
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Content before or after the label: an icon sized for the button, or any element (a `Kbd`).
enum Adornment {
    Icon(IconName),
    Element(AnyElement),
}

/// Per-size metrics (web `SIZE`). The loading spinner takes the icon size: the web passes `size={12 | 14}` but the
/// button's `[&_svg]:size-3.5 / size-4` rule overrides every svg inside it.
struct Metrics {
    height: f32,
    pad: f32,
    text: crate::tokens::TextStep,
    icon: f32,
}

fn metrics(size: Size, theme: &Theme) -> Metrics {
    let t = &theme.text;
    let height = size.control_height(theme);
    match size {
        Size::Sm => Metrics { height, pad: 12., text: t.sm, icon: 14. },
        Size::Md => Metrics { height, pad: 14., text: t.base, icon: 16. },
        Size::Lg => Metrics { height, pad: 18., text: t.md, icon: 16. },
    }
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: Option<SharedString>,
    variant: ButtonVariant,
    size: Size,
    state: Option<ControlState>,
    loading: bool,
    disabled: bool,
    selected: bool,
    leading: Option<Adornment>,
    trailing: Option<Adornment>,
    full_width: bool,
    /// IconButton: square, `rounded-hz-control` (or round, see [`IconButton::round`]).
    square: bool,
    /// IconButton: a circle (web `Button size=sm className="w-hz-control-sm px-0"`).
    round: bool,
    aria_label: Option<SharedString>,
    corners: Corners<bool>,
    tab_stop: bool,
    on_click: Option<ClickHandler>,
    style: StyleRefinement,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::bare(id.into(), Some(label.into()))
    }

    fn bare(id: ElementId, label: Option<SharedString>) -> Self {
        Button {
            id,
            label,
            variant: ButtonVariant::Secondary,
            size: Size::Md,
            state: None,
            loading: false,
            disabled: false,
            selected: false,
            leading: None,
            trailing: None,
            full_width: false,
            square: false,
            round: false,
            aria_label: None,
            corners: Corners { top_left: true, top_right: true, bottom_right: true, bottom_left: true },
            tab_stop: true,
            on_click: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Renders a hover, pressed or focused look statically (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Shimmer and spinner (in place of the leading icon); clicks ignored; stays focusable.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Faded to 45%, not focusable, no clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Persistent toggled-on look: sunken for `secondary` / `ghost` / `soft`, an AI ring for `ai`.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Icon before the label, sized for the button (14px small, 16px otherwise).
    pub fn leading(mut self, icon: IconName) -> Self {
        self.leading = Some(Adornment::Icon(icon));
        self
    }

    /// Any element before the label.
    pub fn leading_element(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(Adornment::Element(element.into_any_element()));
        self
    }

    /// Icon after the label, sized for the button.
    pub fn trailing(mut self, icon: IconName) -> Self {
        self.trailing = Some(Adornment::Icon(icon));
        self
    }

    /// Any element after the label (a `Kbd` shortcut).
    pub fn trailing_element(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(Adornment::Element(element.into_any_element()));
        self
    }

    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }

    /// Accessible name when the label is not text enough (icon buttons set it from their label).
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Which corners keep the radius (default all); the others are square (web `rounded-l-none` / `rounded-r-none`
    /// in attached button groups and split buttons).
    pub fn corners(mut self, corners: Corners<bool>) -> Self {
        self.corners = corners;
        self
    }

    /// `false`: no focus handle, not in the Tab order, still clickable (web `tabIndex={-1}`: per-row actions of a
    /// list that owns focus; paint its focused look with `.state(ControlState::Focused)`). Default `true`.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Click, or Enter/Space while focused. Not called while disabled or loading.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// How a variant paints in one state.
struct Look {
    /// Tactile recipe, or `None` for the flat variants (soft, ghost) painted with `fill`.
    depth: Option<Depth>,
    fill: Hsla,
    fg: Hsla,
    /// Static wash (static hover/pressed state of filled variants).
    wash: Option<Hsla>,
    /// Static opacity (primary hover/pressed state).
    opacity: Option<f32>,
    sunk: bool,
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Button {
            id, label, variant, size, state, loading, disabled, selected, leading, trailing, full_width, square, round,
            aria_label, corners, tab_stop, on_click, style,
        } = self;
        let focus = (!disabled && tab_stop).then(|| interaction::focus(&id, window, cx));
        let (m, radius, shimmer_peak) = {
            let theme = cx.theme();
            let m = metrics(size, theme);
            let radius = if square && !round { theme.radius.control } else { m.height / 2. };
            (m, radius, theme.color.fg.opacity(0.1))
        };
        // Keyed under the button's id: this runs in the button's own render, outside its element's id scope.
        let shimmer = loading.then(|| shimmer((id.clone(), "shimmer").into(), radius, shimmer_peak, window, cx));
        let theme = cx.theme();
        let c = &theme.color;
        let d = &theme.depth;
        // Live hover/press styles only on an enabled, idle button without a static state.
        let live = !disabled && !loading && state.is_none();
        let hover = state == Some(ControlState::Hover);
        let pressed = state == Some(ControlState::Pressed);
        let sunken = selected && matches!(variant, ButtonVariant::Secondary | ButtonVariant::Ghost | ButtonVariant::Soft);

        let look = if sunken {
            Look { depth: Some(d.key_down.clone()), fill: c.key_down, fg: c.fg, wash: None, opacity: None, sunk: variant == ButtonVariant::Secondary }
        } else {
            let filled = |depth: &Depth, fg: Hsla, wash: Option<Hsla>| Look {
                depth: Some(depth.clone()),
                fill: c.surface,
                fg,
                wash,
                opacity: None,
                sunk: false,
            };
            let darken = |amount: f32| alpha(BLACK, amount).to_hsla();
            match variant {
                ButtonVariant::Secondary if pressed => Look { sunk: true, ..filled(&d.key_down, c.fg, None) },
                ButtonVariant::Secondary => filled(&d.key, c.fg, hover.then_some(c.hover)),
                ButtonVariant::Primary => Look {
                    opacity: if pressed { Some(0.8) } else if hover { Some(0.9) } else { None },
                    ..filled(&d.ink, c.on_ink, None)
                },
                ButtonVariant::Accent | ButtonVariant::Danger => {
                    let depth = if variant == ButtonVariant::Accent { &d.accent } else { &d.danger };
                    let wash = if pressed { Some(darken(0.1)) } else if hover { Some(darken(0.05)) } else { None };
                    filled(depth, c.fg_on_accent, wash)
                }
                ButtonVariant::Ai => {
                    let wash = if pressed { Some(darken(0.05)) } else if hover { Some(alpha(WHITE, 0.1).to_hsla()) } else { None };
                    filled(&d.ai, c.fg_on_accent, wash)
                }
                ButtonVariant::Soft => Look {
                    depth: None,
                    fill: if hover || pressed { c.pressed } else { c.hover_2 },
                    fg: c.fg,
                    wash: None,
                    opacity: None,
                    sunk: false,
                },
                ButtonVariant::Ghost => Look {
                    depth: None,
                    fill: if pressed { c.pressed } else if hover { c.hover } else { gpui::transparent_black() },
                    fg: if hover || pressed { c.fg } else { c.fg_muted },
                    wash: None,
                    opacity: None,
                    sunk: false,
                },
            }
        };

        let focus_ring = if focus.as_ref().is_some_and(|f| f.visible) || state == Some(ControlState::Focused) {
            Some(c.focus_ring)
        } else if selected && variant == ButtonVariant::Ai {
            Some(c.ai_2)
        } else {
            None
        };
        let fg = look.fg;

        let label = label.map(|label| {
            exact_line_with(label, m.text.size, None, Some(FontWeight::MEDIUM), window)
                .debug_selector(|| format!("hz-button-label:{id}"))
                .into_any_element()
        });
        let mut base: Stateful<Div> = div()
            .debug_selector(|| format!("hz-button:{id}"))
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(sp(6.))
            .h(px(m.height))
            .when(square, |this| this.w(px(m.height)))
            .when(!square, |this| this.px(sp(m.pad)))
            .when(full_width, |this| this.w_full())
            .whitespace_nowrap()
            .text_size(px(m.text.size))
            .line_height(px(m.text.line_height))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .when_some(aria_label, |this, label| this.aria_label(label))
            .when_some(focus.as_ref(), |this, focus| this.track_focus(&focus.handle))
            .when(disabled, |this| this.cursor(CursorStyle::OperationNotAllowed))
            .when_some(on_click.filter(|_| !disabled && !loading), |this, handler| this.on_click(handler));
        // A caller text colour (web `text-current` on a dismiss button) holds in every state, hover included.
        let caller_fg = style.text.color;
        base.style().refine(&style);

        // Live states that are plain element styles.
        let base = match variant {
            ButtonVariant::Primary if live => base.hover(|s| s.opacity(0.9)).active(|s| s.opacity(0.8)),
            ButtonVariant::Soft if live && !sunken => {
                let pressed_fill = c.pressed;
                base.hover(move |s| s.bg(pressed_fill))
            }
            ButtonVariant::Ghost if live && !sunken => {
                let (hover_fill, pressed_fill, fg_hover) = (c.hover, c.pressed, caller_fg.unwrap_or(c.fg));
                base.hover(move |s| s.bg(hover_fill).text_color(fg_hover)).active(move |s| s.bg(pressed_fill))
            }
            _ => base,
        }
        .when_some(look.opacity, |this, opacity| this.opacity(opacity));

        let icon_px = m.icon;
        let adornment = |a: Adornment| match a {
            Adornment::Icon(icon) => Icon::new(icon).size(px(icon_px)).into_any_element(),
            Adornment::Element(element) => element,
        };
        let leading = if loading {
            Some(Spinner::new("spinner").size(m.icon).color(fg).into_any_element())
        } else {
            leading.map(adornment)
        };
        let children = [shimmer, leading, label, trailing.map(adornment)].into_iter().flatten();

        match look.depth {
            Some(depth) => {
                let mut surface = Surface::on(base, depth, radius)
                    .height(m.height)
                    .overlay(look.wash)
                    .sunk(look.sunk)
                    .focus_ring(focus_ring)
                    .faded(disabled.then_some(0.45))
                    .corners(corners);
                if live && !sunken {
                    surface = match variant {
                        ButtonVariant::Secondary => {
                            surface.hover_overlay(c.hover).active_depth(&theme.depth.key_down, true)
                        }
                        ButtonVariant::Accent | ButtonVariant::Danger => surface
                            .hover_overlay(alpha(BLACK, 0.05).to_hsla())
                            .active_overlay(alpha(BLACK, 0.1).to_hsla()),
                        ButtonVariant::Ai => surface
                            .hover_overlay(alpha(WHITE, 0.1).to_hsla())
                            .active_overlay(alpha(BLACK, 0.05).to_hsla()),
                        _ => surface,
                    };
                }
                surface.children(children).into_any_element()
            }
            None => round_corners(base.relative(), radius, corners)
                .bg(look.fill)
                .when(disabled, |this| this.opacity(0.45))
                .children(children)
                .when_some(focus_ring, |this, color| {
                    this.child(round_corners(interaction::focus_ring(radius, color), radius + 3., corners))
                })
                .into_any_element(),
        }
    }
}

/// The loading shimmer (web `hz-animate-shimmer`): a band `transparent → fg 10% → transparent`, twice the button's
/// width, sweeping from past the left edge to past the right edge in 1.6 s. Animated, so isolated; nothing under
/// reduced motion (the band rests outside the box).
fn shimmer(id: ElementId, radius: f32, peak: Hsla, window: &mut Window, cx: &mut App) -> AnyElement {
    let style = StyleRefinement::default().absolute().inset_0();
    motion::isolated(id, style, window, cx, |_| Shimmer { radius, peak }, |view: &mut Shimmer| {
        let changed = view.radius != radius || view.peak != peak;
        view.radius = radius;
        view.peak = peak;
        changed
    })
}

struct Shimmer {
    radius: f32,
    peak: Hsla,
}

impl Render for Shimmer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clip = div().size_full().overflow_hidden().rounded(px(self.radius));
        if motion::reduced(cx) {
            return clip;
        }
        let (peak, clear) = (self.peak, self.peak.opacity(0.));
        let half = |from: Hsla, to: Hsla| {
            div().flex_1().h_full().bg(linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.)))
        };
        let band = div().absolute().top_0().bottom_0().w(relative(2.)).flex().child(half(clear, peak)).child(half(peak, clear));
        clip.child(
            band.with_animation("sweep", Animation::new(Duration::from_millis(1600)).repeat(), |band, t| {
                band.left(relative(-2. + 3. * t))
            }),
        )
    }
}

/// Square icon-only button (web `IconButton`): `ghost` by default, `rounded-hz-control`, the control height square.
#[derive(IntoElement)]
pub struct IconButton {
    button: Button,
    icon: IconName,
    label: Option<SharedString>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: IconName) -> Self {
        let mut button = Button::bare(id.into(), None);
        button.variant = ButtonVariant::Ghost;
        button.square = true;
        IconButton { button, icon, label: None }
    }

    /// Accessible name (web `label`, also the web tooltip text).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// A circle instead of the control-radius square (web round icon buttons: `w-hz-control-sm px-0` on a pill).
    pub fn round(mut self, round: bool) -> Self {
        self.button.round = round;
        self
    }

    /// `Ghost` (default), `Secondary` or `Ai`.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.button = self.button.variant(variant);
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.button = self.button.size(size);
        self
    }

    pub fn state(mut self, state: ControlState) -> Self {
        self.button = self.button.state(state);
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.button = self.button.loading(loading);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self
    }

    /// Toggled-on look: sunken ghost / keycap, AI ring.
    pub fn selected(mut self, selected: bool) -> Self {
        self.button = self.button.selected(selected);
        self
    }

    /// Which corners keep the radius (attached groups square the inner ones).
    pub fn corners(mut self, corners: Corners<bool>) -> Self {
        self.button = self.button.corners(corners);
        self
    }

    /// `false`: not in the Tab order, still clickable (see [`Button::tab_stop`]).
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.button = self.button.tab_stop(tab_stop);
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.button = self.button.on_click(handler);
        self
    }
}

/// Refines the inner button's element, as [`Button`]'s `Styled` does. A text colour set here holds in every state,
/// hover included (web `text-current hover:text-current` on the Banner's dismiss button).
impl Styled for IconButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.button.style()
    }
}

impl RenderOnce for IconButton {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let IconButton { mut button, icon, label } = self;
        if !button.loading {
            button = button.leading(icon);
        }
        match label {
            Some(label) => button.aria_label(label),
            None => button,
        }
    }
}
