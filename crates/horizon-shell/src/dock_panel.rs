//! `DockPanel` (web `shell/DockPanel.tsx`; GPUIX `shell/DockPanel.tsx`): a floating tool-window panel: a header
//! with the title and actions, optional underline tabs, and the body.
//!
//! Web: `flex min-h-0 min-w-0 flex-col overflow-hidden`; standalone `rounded-hz-card bg-hz-panel shadow-hz-1`; inside an
//! `AppFrame` slot ([`DockPanel::flush`]) the slot owns that chrome and the panel fills it. Header `flex h-10 shrink-0
//! items-center gap-1 pl-3.5 pr-2`: the title (`text-hz-sm font-semibold fg`), a spacer, then the actions (default: a
//! small ghost Hide button, "Minus"). Tabs: `Tabs` underline `sm`, list `px-2.5`, no gap above the body; the body
//! stays the same element across tab switches (the caller switches its content from the active tab), as on the web.
//! The body is `min-h-0 flex-1` and scrolls vertically when its content is taller (a `ProblemsList` or `Tree` given a
//! height scrolls itself).
//!
//! Tabs value flow: `active_tab` + `on_active_tab_change` (controlled) or `default_active_tab` (keyed state).

use horizon_core::sp;
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Refineable, RenderOnce,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px,
};
use horizon_core::components::{IconButton, IconName};
use horizon_core::{ActiveTheme, Size, Surface};
use horizon_core::components::text::web_text;
use horizon_navigation::{TabItem, Tabs, TabsSize, TabsVariant};
use std::rc::Rc;

/// One header tab (web `DockPanelTab`).
#[derive(Clone, Debug, PartialEq)]
pub struct DockPanelTab {
    pub id: SharedString,
    pub label: SharedString,
    pub count: Option<u64>,
}

impl DockPanelTab {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        DockPanelTab { id: id.into(), label: label.into(), count: None }
    }

    pub fn count(mut self, count: u64) -> Self {
        self.count = Some(count);
        self
    }
}

type TabChange = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
type HideHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct DockPanel {
    id: ElementId,
    title: SharedString,
    tabs: Vec<DockPanelTab>,
    active_tab: Option<SharedString>,
    default_active_tab: Option<SharedString>,
    on_active_tab_change: Option<TabChange>,
    actions: Option<Vec<AnyElement>>,
    on_hide: Option<HideHandler>,
    flush: bool,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl DockPanel {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        DockPanel {
            id: id.into(),
            title: title.into(),
            tabs: Vec::new(),
            active_tab: None,
            default_active_tab: None,
            on_active_tab_change: None,
            actions: None,
            on_hide: None,
            flush: false,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    pub fn tabs(mut self, tabs: impl IntoIterator<Item = DockPanelTab>) -> Self {
        self.tabs = tabs.into_iter().collect();
        self
    }

    pub fn active_tab(mut self, id: impl Into<SharedString>) -> Self {
        self.active_tab = Some(id.into());
        self
    }

    pub fn default_active_tab(mut self, id: impl Into<SharedString>) -> Self {
        self.default_active_tab = Some(id.into());
        self
    }

    pub fn on_active_tab_change(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_active_tab_change = Some(Rc::new(f));
        self
    }

    /// Replaces the default header buttons (Hide).
    pub fn actions<E: IntoElement>(mut self, actions: impl IntoIterator<Item = E>) -> Self {
        self.actions = Some(actions.into_iter().map(IntoElement::into_any_element).collect());
        self
    }

    /// Called by the default Hide button (inside an `AppFrame`, pass [`crate::FrameSlot::hide`]).
    pub fn on_hide(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_hide = Some(Rc::new(f));
        self
    }

    /// Inside an `AppFrame` slot: no own radius, fill or shadow; fills the slot.
    pub fn flush(mut self, flush: bool) -> Self {
        self.flush = flush;
        self
    }
}

impl ParentElement for DockPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for DockPanel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn part(id: &ElementId, name: &'static str) -> ElementId {
    (id.clone(), name).into()
}

impl RenderOnce for DockPanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let DockPanel {
            id, title, tabs, active_tab, default_active_tab, on_active_tab_change, actions, on_hide, flush, children,
            style,
        } = self;
        let theme = cx.theme();
        let c = theme.color;
        let sm = theme.text.sm;
        let actions = actions.unwrap_or_else(|| {
            let hide = IconButton::new(part(&id, "hide"), IconName::Minus).label("Hide").size(Size::Sm);
            let hide = match on_hide {
                Some(f) => hide.on_click(move |_, window, cx| f(window, cx)),
                None => hide,
            };
            vec![hide.into_any_element()]
        });
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(4.))
            .h(sp(40.))
            // web: pl-3.5
            .pl(sp(14.))
            .pr(sp(8.))
            .child(
                div()
                    .text_size(px(sm.size))
                    .line_height(px(sm.line_height))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg)
                    .child(web_text(title.clone())),
            )
            .child(div().flex_1())
            .children(actions);
        let tabs = (!tabs.is_empty()).then(|| {
            let items = tabs.iter().map(|t| {
                let item = TabItem::new(t.id.clone(), t.label.clone());
                match t.count {
                    Some(count) => item.count(count),
                    None => item,
                }
            });
            let tabs_el = Tabs::new(part(&id, "tabs"))
                .variant(TabsVariant::Underline)
                .size(TabsSize::Sm)
                .aria_label(format!("{title} views"))
                .items(items);
            let tabs_el = match (active_tab, default_active_tab) {
                (Some(value), _) => tabs_el.value(value),
                (None, Some(value)) => tabs_el.default_value(value),
                (None, None) => tabs_el,
            };
            let tabs_el = match on_active_tab_change {
                Some(f) => tabs_el.on_value_change(move |value, window, cx| f(value, window, cx)),
                None => tabs_el,
            };
            div().flex_none().px(sp(10.)).child(tabs_el)
        });
        let body = div()
            .id(part(&id, "body"))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(children);
        let mut base = div().flex().flex_col().min_h_0().min_w_0().overflow_hidden();
        if flush {
            base = base.flex_1().size_full();
            base.style().refine(&style);
            return base.child(header).children(tabs).child(body).into_any_element();
        }
        base.style().refine(&style);
        let depth = theme.depth.elevation_on(1, theme.oklch.panel);
        Surface::on(base, depth, theme.radius.card).child(header).children(tabs).child(body).into_any_element()
    }
}
