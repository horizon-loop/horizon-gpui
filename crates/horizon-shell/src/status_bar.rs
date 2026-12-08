//! `StatusBar` and `StatusBarItem` (web `shell/StatusBar.tsx`; GPUIX `shell/StatusBar.tsx`).
//!
//! Bar: `flex h-[30px] shrink-0 items-center gap-0.5 px-3`, flat on the canvas: the left slot (a path, usually
//! `Breadcrumbs` sm), a spacer, an optional running task (`mr-1 gap-2 px-2 text-hz-sm fg-muted`: a 120px `xs`
//! `ProgressBar`, indeterminate without a value, and its label), then the right items.
//!
//! Item: `inline-flex h-[22px] shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full px-2 text-hz-sm`, 12px
//! icons; `fg-muted`, or the tone's foreground (`TONE_FG`); an `ai` item keeps ink text and paints only its icon
//! `ai-2`. With `on_click` it is a button (`hover:bg-hz-hover hover:text-hz-fg`, focus ring); a `tooltip` shows above
//! it (a static item with a tooltip still takes focus, so keyboard users reach it).

use horizon_core::sp;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, Refineable, RenderOnce,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use horizon_core::components::text::exact_line_with;
use horizon_core::components::{Icon, IconName};
use horizon_core::infra::anchor::Side;
use horizon_core::infra::tooltip::Tooltip;
use horizon_core::{ActiveTheme, Tone, interaction};
use horizon_feedback::{ProgressBar, ProgressSize};
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

enum ItemIcon {
    Icon(IconName),
    Element(AnyElement),
}

/// One cell of the status bar.
#[derive(IntoElement)]
pub struct StatusBarItem {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<ItemIcon>,
    tone: Tone,
    tooltip: Option<SharedString>,
    mono: bool,
    on_click: Option<ClickHandler>,
    style: StyleRefinement,
}

impl StatusBarItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        StatusBarItem {
            id: id.into(),
            label: Some(label.into()),
            icon: None,
            tone: Tone::Neutral,
            tooltip: None,
            mono: false,
            on_click: None,
            style: StyleRefinement::default(),
        }
    }

    /// A 12px icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(ItemIcon::Icon(icon));
        self
    }

    /// Any element before the label (a `StatusDot`).
    pub fn icon_element(mut self, element: impl IntoElement) -> Self {
        self.icon = Some(ItemIcon::Element(element.into_any_element()));
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Shown above the item on hover and keyboard focus.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// The label in the mono family (web `font-hz-mono`, the caret position).
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    /// Makes the item a button.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for StatusBarItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for StatusBarItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let StatusBarItem { id, label, icon, tone, tooltip, mono, on_click, style } = self;
        let focusable = on_click.is_some() || tooltip.is_some();
        let focus = focusable.then(|| interaction::focus(&id, window, cx));
        let (size, mono_family) = {
            let theme = cx.theme();
            (theme.text.sm, theme.font.mono.clone())
        };
        let family = mono.then_some(mono_family);
        let label = label.map(|label| exact_line_with(label, size.size, family.clone(), None, window));
        let theme = cx.theme();
        let c = theme.color;
        let colors = tone.colors(theme);
        let fg = if tone == Tone::Neutral { c.fg_muted } else { colors.fg };
        let icon = icon.map(|icon| match icon {
            ItemIcon::Icon(name) => {
                let glyph = Icon::new(name).size(sp(12.));
                if tone == Tone::Ai { glyph.color(c.ai_2).into_any_element() } else { glyph.into_any_element() }
            }
            ItemIcon::Element(element) => element,
        });
        let mut base = div()
            .id(id.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(6.))
            .h(sp(22.))
            .px(sp(8.))
            .rounded_full()
            .whitespace_nowrap()
            .text_size(px(size.size))
            .line_height(px(size.line_height))
            .text_color(fg)
            .when_some(family, |this, family| this.font_family(family))
            .children(icon)
            .children(label);
        base.style().refine(&style);
        let base = match &focus {
            Some(focus) => base
                .track_focus(&focus.handle)
                .when(focus.visible, |this| this.child(interaction::focus_ring(11., c.focus_ring))),
            None => base,
        };
        let item = match on_click {
            Some(handler) => {
                let (hover, fg_hover) = (c.hover, c.fg);
                base.cursor_pointer()
                    .hover(move |s| s.bg(hover).text_color(fg_hover))
                    .on_click(move |event, window, cx| handler(event, window, cx))
                    .into_any_element()
            }
            None => base.into_any_element(),
        };
        match tooltip {
            Some(text) => Tooltip::new((id, "tip"), text).side(Side::Top).child(item).into_any_element(),
            None => item,
        }
    }
}

/// A running task shown in the bar (web `progress`): `value` 0..=100, `None` = indeterminate.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusProgress {
    pub label: SharedString,
    pub value: Option<f32>,
}

impl StatusProgress {
    pub fn indeterminate(label: impl Into<SharedString>) -> Self {
        StatusProgress { label: label.into(), value: None }
    }

    pub fn value(label: impl Into<SharedString>, value: f32) -> Self {
        StatusProgress { label: label.into(), value: Some(value) }
    }
}

/// Window status bar, flat on the canvas.
#[derive(IntoElement)]
pub struct StatusBar {
    id: ElementId,
    left: Vec<AnyElement>,
    right: Vec<AnyElement>,
    progress: Option<StatusProgress>,
    animated: bool,
    style: StyleRefinement,
}

impl StatusBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        StatusBar {
            id: id.into(),
            left: Vec::new(),
            right: Vec::new(),
            progress: None,
            animated: true,
            style: StyleRefinement::default(),
        }
    }

    /// The left slot (the path).
    pub fn left(mut self, element: impl IntoElement) -> Self {
        self.left.push(element.into_any_element());
        self
    }

    /// One right-hand item, in order.
    pub fn right(mut self, element: impl IntoElement) -> Self {
        self.right.push(element.into_any_element());
        self
    }

    /// Right-hand items, in order.
    pub fn right_items<E: IntoElement>(mut self, items: impl IntoIterator<Item = E>) -> Self {
        self.right.extend(items.into_iter().map(IntoElement::into_any_element));
        self
    }

    pub fn progress(mut self, progress: StatusProgress) -> Self {
        self.progress = Some(progress);
        self
    }

    /// `false`: the indeterminate bar rests (no frames). Default true.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

impl Styled for StatusBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for StatusBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let StatusBar { id, left, right, progress, animated, style } = self;
        let sm = cx.theme().text.sm;
        let progress = progress.map(|p| {
            let label = exact_line_with(p.label.clone(), sm.size, None, None, window);
            let bar = ProgressBar::new((id.clone(), "progress"))
                .size(ProgressSize::Xs)
                .show_value(false)
                .animated(animated)
                .w(sp(120.));
            let bar = match p.value {
                Some(value) => bar.value(value),
                None => bar.indeterminate(true),
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(sp(8.))
                .mr(sp(4.))
                .px(sp(8.))
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .text_color(cx.theme().color.fg_muted)
                .child(bar)
                .child(label)
        });
        // `w_full`: as the title bar, the bar fills its slot so the right items sit at the right edge.
        let mut root = div().flex().flex_none().items_center().gap(sp(2.)).w_full().h(sp(30.)).px(sp(12.));
        root.style().refine(&style);
        root.children(left).child(div().flex_1()).children(progress).children(right)
    }
}
