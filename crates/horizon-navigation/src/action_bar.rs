//! `ActionBar` (web `overlays/ActionBar.tsx`; GPUIX `overlays/ActionBar.tsx`): a tray pill of keys for acting on a
//! selection: close, a title and count, then the actions.
//!
//! Look: `hz-tray flex items-center rounded-hz-tray p-2 text-hz-fg`, gap 8 (web `gap-2.5`, 10: narrowed so the tray's
//! 8px edge is not tighter than the gap between its keys, padding.md P4); a small round close [`Key`]; the title
//! `text-[15px] font-semibold` (truncates); the count `hz-caps text-hz-sm fg-subtle` after a "· "; a spacer; extra
//! children; then one 42px [`Key`] per action, the confirming one statically pressed. `floating` pins the bar at the
//! bottom centre of the nearest positioned ancestor (web `fixed bottom-6 left-1/2 -translate-x-1/2`, inside a
//! `translateZ(0)` container) and slides it up on entry (`hz-animate-slide-up`: 6px + fade over `dur-3`, once).

use horizon_core::sp;
use crate::collapsible::CAPS_TRACKING;
use crate::motion::{animate, ease_out};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, ElementId, FontWeight, IntoElement, ParentElement,
    Refineable, RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use horizon_actions::{Key, KeyLook, KeyShape, KeySize};
use horizon_core::components::text::web_text;
use horizon_core::components::{IconName, Text, TextSize};
use horizon_core::{ActiveTheme, ControlState, Surface};
use std::rc::Rc;
use std::time::Duration;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One action key.
pub struct ActionBarAction {
    id: SharedString,
    label: SharedString,
    icon: IconName,
    confirm: bool,
    on_select: Option<ClickHandler>,
}

impl ActionBarAction {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, icon: IconName) -> Self {
        ActionBarAction { id: id.into(), label: label.into(), icon, confirm: false, on_select: None }
    }

    /// The confirming action: its key sits pressed.
    pub fn confirm(mut self, confirm: bool) -> Self {
        self.confirm = confirm;
        self
    }

    pub fn on_select(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

#[derive(IntoElement)]
pub struct ActionBar {
    id: ElementId,
    title: Option<SharedString>,
    count: Option<SharedString>,
    on_close: Option<ClickHandler>,
    actions: Vec<ActionBarAction>,
    children: Vec<AnyElement>,
    floating: bool,
    entry_motion: bool,
    style: StyleRefinement,
}

impl ActionBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        ActionBar {
            id: id.into(),
            title: None,
            count: None,
            on_close: None,
            actions: Vec::new(),
            children: Vec::new(),
            floating: false,
            entry_motion: true,
            style: StyleRefinement::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Muted mono caps after the title.
    pub fn count(mut self, count: impl Into<SharedString>) -> Self {
        self.count = Some(count.into());
        self
    }

    pub fn on_close(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = ActionBarAction>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// Pinned at the bottom centre of the nearest positioned ancestor, sliding up on entry.
    pub fn floating(mut self, floating: bool) -> Self {
        self.floating = floating;
        self
    }

    /// Whether a floating bar slides up when it first renders (default true). Off for bars that are already in place
    /// when their page appears (restored state, static specimens).
    pub fn entry_motion(mut self, entry_motion: bool) -> Self {
        self.entry_motion = entry_motion;
        self
    }
}

impl ParentElement for ActionBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ActionBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ActionBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ActionBar { id, title, count, on_close, actions, children, floating, entry_motion, style } = self;
        let slide = floating && entry_motion && animate(cx);
        let theme = cx.theme();
        let c = theme.color;
        let d3 = theme.duration.d3;
        let base_line = theme.text.base.line_height;

        // 1.1 depth budget: the tray is the raised thing; its keys are ghosts (square: 8 = tray 16 − padding 8).
        let close = Key::new((id.clone(), "close"), IconName::Close)
            .label("Close")
            .size(KeySize::Sm)
            .shape(KeyShape::Round)
            .look(KeyLook::Ghost)
            .when_some(on_close, |key, handler| key.on_click(move |e, w, cx| handler(e, w, cx)));
        let title = title.map(|title| {
            div()
                .debug_selector(|| "hz-action-bar-title".into())
                .min_w_0()
                .truncate()
                .text_size(px(15.))
                .line_height(px(base_line))
                .font_weight(FontWeight::SEMIBOLD)
                .child(web_text(title))
        });
        let count = count.map(|count| {
            div()
                .debug_selector(|| "hz-action-bar-count".into())
                .flex()
                .flex_none()
                .items_center()
                .text_color(c.fg_subtle)
                .child(Text::new(format!("· {count}")).size(TextSize::Sm).caps().tracking(CAPS_TRACKING))
        });
        let keys = actions.into_iter().map(|action| {
            let ActionBarAction { id: action_id, label, icon, confirm, on_select } = action;
            Key::new((id.clone(), action_id), icon)
                .label(label)
                .look(KeyLook::Ghost)
                .w(sp(42.))
                .h(sp(42.))
                .when(confirm, |key| key.state(ControlState::Pressed))
                .when_some(on_select, |key, handler| key.on_click(move |e, w, cx| handler(e, w, cx)))
        });

        // Edge 8 = gap 8 (P4); square keys 8 = tray 16 − padding 8 (P3).
        let mut bar =
            div().debug_selector(|| "hz-action-bar".into()).flex().items_center().gap(sp(8.)).p(px(theme.inset.tray_pad)).text_color(c.fg);
        bar.style().refine(&style);
        let bar = Surface::on(bar, theme.depth.tray.clone(), theme.radius.tray)
            .child(close)
            .children(title)
            .children(count)
            .child(div().flex_1())
            .children(children)
            .children(keys);

        if !floating {
            return bar.into_any_element();
        }
        let holder = div().absolute().left_0().right_0().bottom(px(24.)).flex().justify_center();
        if slide {
            holder
                .child(bar)
                .with_animation(
                    (id, "slide-up"),
                    Animation::new(Duration::from_secs_f32(d3)).with_easing(ease_out),
                    |holder, t| holder.opacity(t).bottom(px(24. - 6. * (1. - t))),
                )
                .into_any_element()
        } else {
            holder.child(bar).into_any_element()
        }
    }
}
