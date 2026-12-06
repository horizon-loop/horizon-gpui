//! The kitchensink app shell (Zeron-style): a transparent title bar over a left sidebar listing every section, and a
//! content pane showing the selected section's page. Glass (default): the window shows the blurred desktop
//! (`WindowBackgroundAppearance::Blurred`) through `theme.color.window` and `theme.color.chrome`.
//!
//! View tree and why (performance rules in `skills/horizon-gpui/SKILL.md`):
//! - `horizon_core::infra::window_root` (window root): the window fill (`theme.color.window`), the base text style
//!   and the overlay host.
//! - [`KitchenSink`] (window content): title bar, the theme / scale / glass toggles and the "Glass…" tuning popover
//!   ([`crate::glass_panel`]). Small: hovering a toggle re-renders only this and reuses both cached children.
//! - [`Sidebar`]: its own entity embedded `.cached(..)` at a fixed width. Its rows are a `list()`, so hovering a row
//!   re-renders the sidebar alone; the page's scene is reused.
//! - [`SectionPage`]: one entity per opened section (kept, so switching back is free), embedded `.cached(..)`. The
//!   page is one `list()` of the section's short rows; scrolling or hovering re-renders only its visible rows.

use crate::registry::{Category, Page, Row, Section};
use crate::sections;
use gpui::{
    AnyElement, App, AppContext, Bounds, ClickEvent, Context, Div, ElementId, Entity, EventEmitter, FontWeight,
    InteractiveElement, IntoElement, ListAlignment, ListState, MouseButton, ParentElement, Pixels, Render,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, div, list, point, prelude::FluentBuilder, px, size,
};
use horizon_core::infra::window_root;
use horizon_core::prelude::*;
use std::collections::HashMap;

pub const SIDEBAR_W: f32 = 240.;
/// Title-bar row height; the sidebar's top strip (behind the traffic lights) matches it.
pub const TITLEBAR_H: f32 = 44.;
/// macOS traffic lights are 14 px tall: top 15 centres them in the title-bar row.
const TRAFFIC_LIGHTS: (f32, f32) = (16., 15.);
const PAGE_PAD_X: f32 = 32.;
/// Rows built beyond the viewport, so a short scroll reveals rows already laid out.
const PAGE_OVERDRAW: f32 = 400.;
/// Content column cap: wider windows keep readable rows.
const PAGE_MAX_W: f32 = 1040.;
/// The "Glass…" panel's width.
#[cfg(feature = "glass-panel")]
const GLASS_PANEL_W: f32 = 340.;

pub fn background(glass: bool) -> WindowBackgroundAppearance {
    if glass { WindowBackgroundAppearance::Blurred } else { WindowBackgroundAppearance::Opaque }
}

/// Whether the window's AppKit content view holds GPUI's blur view (`BlurredView`, an `NSVisualEffectView` subclass
/// that `set_background_appearance(Blurred)` inserts and any other appearance removes; gpui-pre-macos 0.3.7
/// `window.rs:1857-1895`), and whether the `NSWindow` is non-opaque. GPUI has no getter for the background
/// appearance, so `measure` reads AppKit to prove a glass toggle reached the platform. `None` off macOS or headless.
// `objc`'s `msg_send!` expands `cfg(feature = "cargo-clippy")` checks.
#[allow(unexpected_cfgs)]
pub fn blur_view_present(window: &Window) -> Option<(bool, bool)> {
    #[cfg(target_os = "macos")]
    {
        use objc::runtime::{BOOL, NO, Object};
        use objc::{msg_send, sel, sel_impl};
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
        let view = handle.ns_view.as_ptr() as *mut Object;
        // SAFETY: `view` is the live GPUI NSView of this window (we're on the main thread inside a GPUI callback);
        // only read-only AppKit getters are sent.
        unsafe {
            let ns_window: *mut Object = msg_send![view, window];
            if ns_window.is_null() {
                return None;
            }
            let opaque: BOOL = msg_send![ns_window, isOpaque];
            let content: *mut Object = msg_send![ns_window, contentView];
            let subviews: *mut Object = msg_send![content, subviews];
            let count: usize = msg_send![subviews, count];
            let blur = (0..count).any(|ix| {
                let subview: *mut Object = msg_send![subviews, objectAtIndex: ix];
                (*subview).class().name() == "BlurredView"
            });
            Some((blur, opaque == NO))
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        None
    }
}

/// The side display kitchensink windows open on, and a `width` x `height` box centred on it: the leftmost display,
/// or the rightmost with `KS_DISPLAY=right` (whichever side screen nobody is working on).
pub fn side_bounds(width: f32, height: f32, cx: &App) -> (Option<gpui::DisplayId>, Bounds<Pixels>) {
    let displays = cx.displays().into_iter().map(|display| display.id());
    let display = if std::env::var("KS_DISPLAY").is_ok_and(|side| side == "right") {
        displays.max_by(|a, b| display_x(*a).total_cmp(&display_x(*b)))
    } else {
        displays.min_by(|a, b| display_x(*a).total_cmp(&display_x(*b)))
    };
    (display, Bounds::centered(display, size(px(width), px(height)), cx))
}

/// A display's left edge in global coordinates. GPUI's `PlatformDisplay::bounds` puts every display at the origin
/// (`gpui-pre-macos display.rs`), so ask CoreGraphics; the macOS `DisplayId` is the `CGDirectDisplayID`.
#[cfg(target_os = "macos")]
fn display_x(id: gpui::DisplayId) -> f64 {
    #[repr(C)]
    struct CGRect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGDisplayBounds(display: u32) -> CGRect;
    }
    // SAFETY: CGDisplayBounds takes any display id and returns an empty rect for unknown ones.
    unsafe { CGDisplayBounds(u64::from(id) as u32) }.x
}

#[cfg(not(target_os = "macos"))]
fn display_x(id: gpui::DisplayId) -> f64 {
    u64::from(id) as f64
}

/// Opens the shell on the side display ([`side_bounds`]) without focus or app activation (kitchensink windows run
/// while someone keeps working on the other screens). Glass follows `cx.theme().glass`.
pub fn open_shell(section: &'static Section, width: f32, height: f32, cx: &mut App) -> (gpui::AnyWindowHandle, Entity<KitchenSink>) {
    let (display_id, bounds) = side_bounds(width, height, cx);
    let glass = cx.theme().glass;
    let mut shell = None;
    let window = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                display_id,
                titlebar: Some(TitlebarOptions {
                    title: Some("HorizonUI kitchensink".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(TRAFFIC_LIGHTS.0), px(TRAFFIC_LIGHTS.1))),
                }),
                // The title bar and the sidebar's top strip drag the window themselves ([`drag_region`]), so AppKit
                // neither swallows clicks on the title-bar toggles nor delays them.
                app_owns_titlebar_drag: true,
                window_background: background(glass),
                window_min_size: Some(size(px(720.), px(480.))),
                focus: false,
                ..Default::default()
            },
            |window, cx| {
                let entity = cx.new(|cx| KitchenSink::new(section, window, cx));
                shell = Some(entity.clone());
                window_root(entity.into(), window, cx)
            },
        )
        .expect("open kitchensink window");
    (window.into(), shell.expect("window content built"))
}

thread_local! {
    /// A left press landed on a drag strip and has not been released or turned into a window drag yet.
    static DRAG_ARMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Mouse handling of a custom title-bar strip (Zeron's pattern, `/tmp/zeron/crates/ui/src/shell.rs:6355-6392`): a
/// press arms the drag; the first move with the button held hands it to AppKit's native drag session
/// (`start_window_move`); a double click runs the system title-bar action (zoom or minimise). Starting the session
/// only on a held move keeps AppKit from resolving a quick second click inside it as its own double-click (which,
/// with ours, would zoom twice). Interactive children stop mouse-down propagation, so they never arm it.
fn drag_region(strip: gpui::Stateful<Div>) -> gpui::Stateful<Div> {
    strip
        .window_control_area(gpui::WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |_, _, _| DRAG_ARMED.set(true))
        .on_mouse_up(MouseButton::Left, |_, _, _| DRAG_ARMED.set(false))
        .on_mouse_move(|event, window, _| {
            if event.pressed_button == Some(MouseButton::Left) && DRAG_ARMED.replace(false) {
                window.start_window_move();
            }
        })
        .on_click(|event, window, _| {
            if event.click_count() == 2 {
                window.titlebar_double_click();
            }
        })
}

/// Window content: the shell.
pub struct KitchenSink {
    sidebar: Entity<Sidebar>,
    selected: &'static Section,
    pages: HashMap<&'static str, Entity<SectionPage>>,
    /// The "Glass…" popover's content, kept so its controls keep their state between openings.
    #[cfg(feature = "glass-panel")]
    glass_panel: Entity<crate::glass_panel::GlassPanel>,
}

impl KitchenSink {
    pub fn new(section: &'static Section, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sidebar = cx.new(|_| Sidebar::new(section.id));
        cx.subscribe_in(&sidebar, window, |this, _, event: &SelectSection, window, cx| {
            this.select(event.0, window, cx);
        })
        .detach();
        let mut this = Self {
            sidebar,
            selected: section,
            pages: HashMap::new(),
            #[cfg(feature = "glass-panel")]
            glass_panel: cx.new(crate::glass_panel::GlassPanel::new),
        };
        this.page(section, window, cx);
        this
    }

    pub fn selected(&self) -> &'static Section {
        self.selected
    }

    /// Shows `section`'s page (building it on first visit) and marks it in the sidebar.
    pub fn select(&mut self, section: &'static Section, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.id == section.id {
            return;
        }
        self.selected = section;
        self.page(section, window, cx);
        self.sidebar.update(cx, |sidebar, cx| sidebar.set_selected(section.id, cx));
        cx.notify();
    }

    fn page(&mut self, section: &'static Section, window: &mut Window, cx: &mut Context<Self>) -> Entity<SectionPage> {
        if let Some(page) = self.pages.get(section.id) {
            return page.clone();
        }
        let mut rows = Page::default();
        (section.build)(&mut rows, window, cx);
        let page = cx.new(|_| SectionPage::new(section, rows));
        self.pages.insert(section.id, page.clone());
        page
    }

    /// Glass on/off at runtime: the window's background appearance and the theme's window/chrome fills. Turning it
    /// on creates a new AppKit blur view, which gets the glass panel's blur settings.
    pub fn set_glass(glass: bool, window: &mut Window, cx: &mut App) {
        window.set_background_appearance(background(glass));
        if glass {
            crate::glass_panel::apply(window, false);
        }
        Theme::set_glass(glass, cx);
    }

    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let category = sections::category_of(self.selected.id).map_or("", |category: &Category| category.title);
        let dark = theme.name == ThemeName::Dark;
        let glass = theme.glass;
        let scale = theme.scale;
        let bar = drag_region(div().id("title-bar"))
            .relative()
            .flex_none()
            .h(px(TITLEBAR_H))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(theme.color.chrome)
            .child(Text::new(category).size(TextSize::Md).color(theme.color.fg_subtle))
            .child(Text::new("/").size(TextSize::Md).color(theme.color.fg_disabled))
            .child(Text::new(self.selected.title).size(TextSize::Md).weight(FontWeight::SEMIBOLD))
            .child(div().flex_1())
            .child(
                segmented("theme", theme)
                    .child(segment("light", "Light", !dark, theme).on_click(|_, _, cx| Theme::set(ThemeName::Light, cx)))
                    .child(segment("dark", "Dark", dark, theme).on_click(|_, _, cx| Theme::set(ThemeName::Dark, cx))),
            )
            .child(
                segmented("scale", theme)
                    .child(segment("scale-small", "Small", scale == Scale::Small, theme).on_click(|_, _, cx| Theme::set_scale(Scale::Small, cx)))
                    .child(segment("scale-regular", "Regular", scale == Scale::Regular, theme).on_click(|_, _, cx| Theme::set_scale(Scale::Regular, cx)))
                    .child(segment("scale-large", "Large", scale == Scale::Large, theme).on_click(|_, _, cx| Theme::set_scale(Scale::Large, cx))),
            )
            .child(
                segmented("glass", theme)
                    .child(segment("glass-on", "Glass", glass, theme).on_click(|_, window, cx| KitchenSink::set_glass(true, window, cx)))
                    .child(segment("glass-off", "Opaque", !glass, theme).on_click(|_, window, cx| KitchenSink::set_glass(false, window, cx))),
            );
        #[cfg(feature = "glass-panel")]
        let bar = {
            let panel = self.glass_panel.clone();
            bar.child(
                // Presses on the button are not window drags.
                div().id("glass-panel-trigger").on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(
                    Popover::new("glass-panel", move |_, _| panel.clone())
                        .side(Side::Bottom)
                        .align(Align::End)
                        .width(Some(GLASS_PANEL_W))
                        .trigger_with(|toggle| {
                            Button::new("glass-tune", "Glass…")
                                .size(Size::Sm)
                                .variant(ButtonVariant::Ghost)
                                .on_click(move |_, window, cx| toggle.toggle(window, cx))
                        }),
                ),
            )
        };
        bar.child(hairline(theme).bottom_0())
    }
}

/// A horizontal 1px line that takes no layout (`line-soft`), placed by the caller (`.top_0()` / `.bottom_0()`).
fn hairline(theme: &Theme) -> Div {
    div().absolute().left_0().right_0().h(px(1.)).bg(theme.color.line_soft)
}

/// A two-option switch: a sunken tray holding segments.
fn segmented(id: &'static str, theme: &Theme) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(theme.radius.control))
        .bg(theme.color.well)
        // Clicks on the switch are not window drags.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

fn segment(id: &'static str, label: &'static str, active: bool, theme: &Theme) -> gpui::Stateful<Div> {
    let c = &theme.color;
    div()
        .id(id)
        .h(px(24.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(theme.radius.control - 2.))
        .child(Text::new(label).size(TextSize::Sm).weight(FontWeight::MEDIUM).color(if active { c.fg } else { c.fg_muted }))
        .map(|segment| {
            if active {
                segment.bg(c.surface).shadow(theme.depth.elevation[1].box_shadows())
            } else {
                segment.cursor_pointer().hover(|style| style.bg(c.hover))
            }
        })
}

impl Render for KitchenSink {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page(self.selected, window, cx);
        let title_bar = self.title_bar(cx);
        div()
            .size_full()
            .flex()
            .child(self.sidebar.clone().cached(StyleRefinement::default().w(px(SIDEBAR_W)).h_full().flex_none()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(title_bar)
                    .child(page.cached(StyleRefinement::default().flex_1().min_h_0().w_full())),
            )
    }
}

/// Sidebar → shell: the user picked a section.
pub struct SelectSection(pub &'static Section);

enum SidebarItem {
    Group(&'static str),
    Section(&'static Section),
}

/// The section list: category groups and their sections, as one `list()`.
pub struct Sidebar {
    items: Vec<SidebarItem>,
    selected: &'static str,
    list: ListState,
}

impl EventEmitter<SelectSection> for Sidebar {}

impl Sidebar {
    fn new(selected: &'static str) -> Self {
        let mut items = Vec::new();
        for category in sections::CATEGORIES.iter().filter(|category| !category.sections.is_empty()) {
            items.push(SidebarItem::Group(category.title));
            items.extend(category.sections.iter().map(SidebarItem::Section));
        }
        let list = ListState::new(items.len(), ListAlignment::Top, px(200.));
        Self { items, selected, list }
    }

    fn set_selected(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.selected = id;
        if let Some(ix) = self.items.iter().position(|item| matches!(item, SidebarItem::Section(s) if s.id == id)) {
            self.list.scroll_to_reveal_item(ix);
        }
        cx.notify();
    }

    fn item(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let c = &theme.color;
        match self.items[ix] {
            SidebarItem::Group(title) => div()
                .px(px(20.))
                .pt(px(if ix == 0 { 4. } else { 16. }))
                .pb(px(4.))
                .child(Text::new(title).size(TextSize::Xs).weight(FontWeight::SEMIBOLD).color(c.fg_subtle))
                .into_any_element(),
            SidebarItem::Section(section) => {
                let selected = section.id == self.selected;
                div()
                    .px(px(10.))
                    .py(px(1.))
                    .child(
                        div()
                            .id(ElementId::Name(SharedString::new_static(section.id)))
                            .h(px(28.))
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .rounded(px(theme.radius.control - 2.))
                            .child(
                                Text::new(section.title)
                                    .size(TextSize::Base)
                                    .weight(if selected { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                                    .color(if selected { c.fg } else { c.fg_muted })
                                    .truncate(),
                            )
                            .map(|row| {
                                if selected {
                                    row.bg(c.selected)
                                } else {
                                    row.hover(|style| style.bg(c.hover)).on_click(cx.listener(
                                        move |this, _: &ClickEvent, _, cx| {
                                            this.set_selected(section.id, cx);
                                            cx.emit(SelectSection(section));
                                        },
                                    ))
                                }
                            }),
                    )
                    .into_any_element()
            }
        }
    }
}

impl Render for Sidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.color.chrome)
            // The traffic lights sit in this strip; it drags the window like the title bar.
            .child(drag_region(div().id("sidebar-drag")).flex_none().h(px(TITLEBAR_H)))
            .child(list(self.list.clone(), cx.processor(|this, ix, _, cx| this.item(ix, cx))).flex_1().min_h_0().pb(px(12.)))
            .child(div().absolute().top_0().bottom_0().right_0().w(px(1.)).bg(theme.color.line_soft))
    }
}

/// One section's page: the title header, then the rows its builder added, as one `list()`.
pub struct SectionPage {
    section: &'static Section,
    rows: Vec<Row>,
    list: ListState,
}

impl SectionPage {
    fn new(section: &'static Section, page: Page) -> Self {
        // Item 0 is the page header, the last a bottom spacer.
        let list = ListState::new(page.rows.len() + 2, ListAlignment::Top, px(PAGE_OVERDRAW));
        Self { section, rows: page.rows, list }
    }

    fn row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (fg_muted, fg_subtle) = (theme.color.fg_muted, theme.color.fg_subtle);
        let frame = || div().w_full().max_w(px(PAGE_MAX_W)).px(px(PAGE_PAD_X));
        if ix == 0 {
            return frame()
                .pt(px(28.))
                .pb(px(12.))
                .child(Text::new(self.section.title).size(TextSize::Xxl).weight(FontWeight::SEMIBOLD))
                .into_any_element();
        }
        let Some(row) = self.rows.get(ix - 1) else {
            return div().h(px(48.)).into_any_element();
        };
        match row {
            Row::Heading { title, description } => frame()
                .pt(px(20.))
                .pb(px(10.))
                .child(Text::new(title.clone()).size(TextSize::Lg).weight(FontWeight::SEMIBOLD))
                .children(description.clone().map(|text| Text::new(text).size(TextSize::Sm).color(fg_muted)))
                .into_any_element(),
            Row::Note(text) => {
                frame().pb(px(12.)).child(Text::new(text.clone()).size(TextSize::Md).color(fg_muted)).into_any_element()
            }
            Row::Demo { label, render } => frame()
                .pb(px(16.))
                .child(div().pb(px(6.)).child(Text::new(label.clone()).size(TextSize::Xs).weight(FontWeight::MEDIUM).color(fg_subtle)))
                .child(render(window, cx))
                .into_any_element(),
            Row::Plain(render) => frame().pb(px(12.)).child(render(window, cx)).into_any_element(),
        }
    }
}

impl Render for SectionPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        list(self.list.clone(), cx.processor(|this, ix, window, cx| this.row(ix, window, cx))).size_full()
    }
}
