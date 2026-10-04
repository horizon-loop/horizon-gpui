//! `ResourceChip`: reference to a project, repo or service, a coloured monogram plus its name (web
//! `data/ResourceChip.tsx`).
//!
//! Web: `inline-flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full bg-hz-surface pl-0.5 pr-2
//! text-hz-sm text-hz-fg shadow-hz-btn`; mark `size-5 rounded-hz-chip text-[9px] font-semibold leading-none` on the
//! categorical colour (`on-fill` text) or an image. With `on_click` it is a button: `hover:bg-hz-raised`, the focus
//! ring (`hz-focus-ring`: 2px, 1px outside), static `state` looks (hover = raised, pressed = `bg-hz-pressed`, focused =
//! ring), disabled at 45% opacity with no hover.
//!
//! Disabled: GPUI has no group opacity, so each primitive fades on its own (the mark over the faded face, the face over
//! its faded shadows). The drop shadow is dropped when faded; the 1px ring is outside the face and does not overlap.

use crate::paint::{btn_shadow, initials};
use crate::text::line;
use gpui::{
    App, ClickEvent, CursorStyle, ElementId, FontWeight, ImageSource, IntoElement, ObjectFit, ParentElement,
    RenderOnce, SharedString, Styled, StyledImage, Window, div, img, prelude::*, px,
};
use horizon_core::components::CatColor;
use horizon_core::interaction::{self, focus_ring};
use horizon_core::{ActiveTheme, ControlState};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct ResourceChip {
    id: ElementId,
    name: SharedString,
    monogram: Option<SharedString>,
    color: CatColor,
    avatar: Option<ImageSource>,
    on_click: Option<ClickHandler>,
    state: Option<ControlState>,
    disabled: bool,
}

impl ResourceChip {
    /// `cat-2`, monogram = initials of `name`. `id` is the button's element id when clickable (a domain id).
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        ResourceChip {
            id: id.into(),
            name: name.into(),
            monogram: None,
            color: CatColor::Cat2,
            avatar: None,
            on_click: None,
            state: None,
            disabled: false,
        }
    }

    /// Defaults to the initials of the name.
    pub fn monogram(mut self, monogram: impl Into<SharedString>) -> Self {
        self.monogram = Some(monogram.into());
        self
    }

    pub fn color(mut self, color: CatColor) -> Self {
        self.color = color;
        self
    }

    /// An image instead of the monogram.
    pub fn avatar(mut self, src: impl Into<ImageSource>) -> Self {
        self.avatar = Some(src.into());
        self
    }

    /// Makes the chip a button (click, or Enter/Space when focused).
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Static hover / pressed / focused look (mocks, docs). Clickable chips only.
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Disables a clickable chip.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The monogram the chip shows.
    pub fn mark_text(&self) -> SharedString {
        self.monogram.clone().unwrap_or_else(|| initials(&self.name).into())
    }
}

impl RenderOnce for ResourceChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mark_text = self.mark_text();
        let ResourceChip { id, name, color, avatar, on_click, state, disabled, .. } = self;
        let clickable = on_click.is_some();
        let enabled = clickable && !disabled;
        let focus = enabled.then(|| interaction::focus(&id, window, cx));
        let sm_size = cx.theme().text.sm.size;
        let label = line(name, sm_size, None, None, false, window);
        let mark_label = avatar.is_none().then(|| line(mark_text, 9., None, Some(FontWeight::SEMIBOLD), false, window));
        let cat = color.color(cx);
        let theme = cx.theme();
        let c = &theme.color;
        let chip_r = theme.radius.chip;

        let mark = match avatar {
            Some(src) => img(src).flex_none().size(px(20.)).rounded(px(chip_r)).object_fit(ObjectFit::Cover).into_any_element(),
            None => div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(20.))
                .rounded(px(chip_r))
                .bg(cat)
                .text_color(c.on_fill)
                .text_size(px(9.))
                .line_height(px(9.))
                .children(mark_label)
                .into_any_element(),
        };

        let (static_state, live) = match (clickable, state) {
            (true, Some(state)) => (Some(state), false),
            (true, None) => (None, enabled),
            (false, _) => (None, false),
        };
        let bg = match static_state {
            Some(ControlState::Hover) => c.raised,
            Some(ControlState::Pressed) => c.pressed,
            _ => c.surface,
        };
        let ring_visible =
            static_state == Some(ControlState::Focused) || focus.as_ref().is_some_and(|focus| focus.visible);
        let shadows = if clickable && disabled { btn_shadow(theme).into_iter().filter(|s| s.spread_radius > px(0.)).collect() } else { btn_shadow(theme) };
        let (raised, focus_color) = (c.raised, c.focus_ring);

        let chip = div()
            .id(id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(24.))
            .pl(px(2.))
            .pr(px(8.))
            .rounded_full()
            .bg(bg)
            .shadow(shadows)
            .whitespace_nowrap()
            .text_size(px(sm_size))
            .line_height(px(theme.text.sm.line_height))
            .text_color(c.fg)
            .child(mark)
            .child(label)
            .when(live, |this| this.cursor_pointer().hover(move |style| style.bg(raised)))
            .when(clickable && disabled, |this| this.opacity(0.45).cursor(CursorStyle::OperationNotAllowed))
            .when_some(focus, |this, focus| this.track_focus(&focus.handle))
            .when(ring_visible, |this| this.child(focus_ring(12., focus_color)));
        match on_click.filter(|_| enabled) {
            Some(handler) => chip.on_click(handler),
            None => chip,
        }
    }
}
