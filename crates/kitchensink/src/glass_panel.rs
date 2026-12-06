//! The glass control panel (title bar "Glass…"): live tuning of the theme's glass fills ([`GlassTuning`]), the panel
//! glass switch (translucent menus, lists, popovers, tooltips, the palette, dialogs and sheets) and GPUI's AppKit
//! blur view.
//!
//! # The blur view
//! `set_background_appearance(Blurred)` inserts a `BlurredView` (an `NSVisualEffectView` subclass) below the content
//! view: material `Selection`, state `Active`, blending `behindWindow` (gpui-pre-macos 0.3.7 `window.rs:1874-1893,
//! 3754-3763`). Its `updateLayer` calls `NSVisualEffectView`'s, then walks the layer tree and clears every layer's
//! background colour, hides the `CAChameleonLayer` (the desktop tint) and drops the `colorSaturate` filter
//! (`window.rs:3765-3823`). AppKit runs `updateLayer` again whenever it reconfigures the view (material, blending,
//! key state, appearance), and on a material change the super call rebuilds the backdrop's filters (`sdrNormalize`,
//! `gaussianBlur`, `colorSaturate`) at AppKit's radius, so a one-off tweak of the layer tree would be undone.
//!
//! So the first non-default blur setting replaces `BlurredView`'s `updateLayer` implementation (process-wide, the
//! class is GPUI's) with `macos::update_layer`: the same super call and background clearing, then the tint,
//! saturation and blur radius from [`BLUR`]. With default settings it does exactly what GPUI's does. Every later
//! `updateLayer` re-applies the settings, and a glass toggle's new blur view picks them up on its first one
//! ([`apply`] sets its material and blending). A filter already stripped (saturation turned back on) or an
//! overridden radius (back to AppKit's) only returns with a rebuild: [`set_blur`] round-trips the material.
//!
//! Blur radius: the `CABackdropLayer`'s `gaussianBlur` filter `inputRadius`, through KVC
//! (`filters.gaussianBlur.inputRadius`; private Core Animation, harmless in a dev app). `WindowBackground` has no
//! backdrop layer behind the window, so the radius does nothing there.

// Without the `glass-panel` feature only `apply` (glass toggles) is used.
#![cfg_attr(not(feature = "glass-panel"), allow(dead_code))]

use gpui::Window;
use horizon_core::GlassTuning;
use std::cell::Cell;

/// `NSVisualEffectMaterial` values offered by the panel (AppKit `NSVisualEffectView.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    /// GPUI's choice: a colourless semantic material.
    Selection,
    Sidebar,
    HeaderView,
    WindowBackground,
    UnderWindowBackground,
    HudWindow,
    Popover,
    Menu,
}

impl Material {
    pub const ALL: [Material; 8] = [
        Material::Selection,
        Material::Sidebar,
        Material::HeaderView,
        Material::WindowBackground,
        Material::UnderWindowBackground,
        Material::HudWindow,
        Material::Popover,
        Material::Menu,
    ];

    /// The `NSVisualEffectMaterial` raw value.
    fn ns(self) -> isize {
        match self {
            Material::Selection => 4,
            Material::Menu => 5,
            Material::Popover => 6,
            Material::Sidebar => 7,
            Material::HeaderView => 10,
            Material::WindowBackground => 12,
            Material::HudWindow => 13,
            Material::UnderWindowBackground => 21,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Material::Selection => "Selection",
            Material::Sidebar => "Sidebar",
            Material::HeaderView => "HeaderView",
            Material::WindowBackground => "WindowBackground",
            Material::UnderWindowBackground => "UnderWindowBackground",
            Material::HudWindow => "HUDWindow",
            Material::Popover => "Popover",
            Material::Menu => "Menu",
        }
    }
}

/// `NSVisualEffectBlendingMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blending {
    /// The desktop and windows behind this one (GPUI's).
    BehindWindow,
    /// What this window draws below the blur view.
    WithinWindow,
}

impl Blending {
    pub fn name(self) -> &'static str {
        match self {
            Blending::BehindWindow => "behindWindow",
            Blending::WithinWindow => "withinWindow",
        }
    }
}

/// The blur view's settings. The default is GPUI's look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurTuning {
    pub material: Material,
    pub blending: Blending,
    /// Show AppKit's desktop tint (`CAChameleonLayer`), which GPUI hides.
    pub desktop_tint: bool,
    /// Keep AppKit's `colorSaturate` backdrop filter, which GPUI strips.
    pub saturation: bool,
    /// The backdrop's `gaussianBlur` radius in points; `None` leaves AppKit's.
    pub radius: Option<f32>,
}

impl Default for BlurTuning {
    fn default() -> Self {
        Self { material: Material::Selection, blending: Blending::BehindWindow, desktop_tint: false, saturation: false, radius: None }
    }
}

thread_local! {
    /// The blur settings every `BlurredView` uses (the replaced `updateLayer` is process-wide; AppKit calls it on the
    /// main thread).
    static BLUR: Cell<BlurTuning> = Cell::new(BlurTuning::default());
    /// `BlurredView`'s `updateLayer` has been replaced by [`update_layer`].
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
}

pub fn blur() -> BlurTuning {
    BLUR.get()
}

/// Stores `tuning` and applies it to `window`'s blur view (if glass is on).
pub fn set_blur(tuning: BlurTuning, window: &Window) {
    let old = BLUR.replace(tuning);
    // A stripped `colorSaturate` filter or an overridden radius only returns when AppKit rebuilds the backdrop
    // filters, which it does on a material change.
    let rebuild = (tuning.saturation && !old.saturation) || (old.radius.is_some() && tuning.radius.is_none());
    apply(window, rebuild);
}

/// Pushes the current [`BLUR`] settings to `window`'s blur view: material, blending, and a layer update that applies
/// tint, saturation and radius. `rebuild` first round-trips the material through another one (forcing a layer
/// update in between), so AppKit rebuilds the backdrop filters. Call with `false` after a glass toggle created a new
/// blur view. Does nothing until a setting left the default (GPUI's own `updateLayer` stays in place).
// `objc`'s `msg_send!` expands `cfg(feature = "cargo-clippy")` checks.
#[allow(unexpected_cfgs)]
pub fn apply(window: &Window, rebuild: bool) {
    #[cfg(target_os = "macos")]
    {
        use objc::runtime::YES;
        use objc::{msg_send, sel, sel_impl};
        let tuning = BLUR.get();
        if !INSTALLED.get() && tuning == BlurTuning::default() {
            return;
        }
        // SAFETY: main thread inside a GPUI callback; the view is the window's live `BlurredView`.
        unsafe {
            macos::install();
            let Some(view) = macos::blur_view(window) else { return };
            if rebuild {
                let other = if tuning.material == Material::Menu { Material::Popover } else { Material::Menu };
                let _: () = msg_send![view, setMaterial: other.ns()];
                let _: () = msg_send![view, setNeedsDisplay: YES];
                let _: () = msg_send![view, displayIfNeeded];
            }
            let blending = match tuning.blending {
                Blending::BehindWindow => 0isize,
                Blending::WithinWindow => 1,
            };
            let _: () = msg_send![view, setMaterial: tuning.material.ns()];
            let _: () = msg_send![view, setBlendingMode: blending];
            let _: () = msg_send![view, setNeedsDisplay: YES];
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window, rebuild);
}

/// AppKit's backdrop blur radius (`gaussianBlur` `inputRadius`) for every blurring material offered here (read on
/// macOS 15; `WindowBackground` has no backdrop blur behind the window at all). The radius slider starts here.
pub const APPKIT_BLUR_RADIUS: f32 = 30.;

/// The values as Rust, for the clipboard.
pub fn snippet(theme: horizon_core::ThemeName, glass: bool, panel_glass: bool, tuning: GlassTuning, blur: BlurTuning) -> String {
    let GlassTuning { window_alpha, chrome_alpha, panel_alpha, contrast_guard } = tuning;
    let radius = blur.radius.map_or_else(|| format!("AppKit's ({APPKIT_BLUR_RADIUS:.0})"), |r| format!("{r:.0}"));
    format!(
        "ThemeOptions::new(ThemeName::{theme:?})\n    .glass({glass})\n    .panel_glass({panel_glass})\n    .glass_tuning(GlassTuning {{ window_alpha: {window_alpha:.2}, chrome_alpha: {chrome_alpha:.2}, panel_alpha: {panel_alpha:.2}, contrast_guard: {contrast_guard} }})\n\
         // BlurredView (kitchensink glass panel): material {} ({}), blending {}, desktop tint {}, saturation {}, blur radius {radius}\n",
        blur.material.name(),
        blur.material.ns(),
        blur.blending.name(),
        if blur.desktop_tint { "shown" } else { "hidden" },
        if blur.saturation { "kept" } else { "stripped" },
    )
}

#[cfg(feature = "glass-panel")]
pub use panel::GlassPanel;

#[cfg(feature = "glass-panel")]
mod panel {
    use super::{APPKIT_BLUR_RADIUS, Blending, BlurTuning, Material, blur, set_blur, snippet};
    use crate::app::KitchenSink;
    use gpui::{
        AnyElement, AppContext, ClipboardItem, Context, Entity, FontWeight, IntoElement, ParentElement, Render,
        SharedString, Styled, Window, div, px,
    };
    use horizon_choice::{Slider, Switch};
    use horizon_core::prelude::*;
    use horizon_fields::{Select, SelectOption};

    /// Width of the label column.
    const LABEL_W: f32 = 104.;
    /// Readout width of the sliders, so they line up.
    const READOUT_W: f32 = 36.;

    /// The panel's content (a horizon-core `Popover` shows it on its opaque overlay surface). Created once per
    /// window by the shell. The glass fills live in the theme (`cx.theme().glass_tuning`), the blur settings in
    /// [`super::BLUR`]; the controls only mirror them.
    pub struct GlassPanel {
        window_alpha: Entity<Slider>,
        chrome_alpha: Entity<Slider>,
        panel_alpha: Entity<Slider>,
        radius: Entity<Slider>,
        material: Entity<Select>,
        blending: Entity<Select>,
    }

    impl GlassPanel {
        pub fn new(cx: &mut Context<Self>) -> Self {
            let tuning = cx.theme().glass_tuning;
            let current = blur();
            // A slider drag already redraws the whole window on every move (GPUI refreshes the window while a drag
            // is active, gpui `window.rs:5783-5787`), so the theme's own refresh costs nothing extra.
            let alpha = |value: f32, set: fn(&mut GlassTuning, f32), cx: &mut Context<Self>| {
                cx.new(|cx| {
                    Slider::new(cx)
                        .value([value])
                        .min(0.)
                        .max(1.)
                        .step(0.01)
                        .format(|v| format!("{v:.2}").into())
                        .value_width(READOUT_W)
                        .on_change(move |values, _, cx| {
                            let mut tuning = cx.theme().glass_tuning;
                            set(&mut tuning, values[0]);
                            Theme::set_glass_tuning(tuning, cx);
                        })
                })
            };
            let window_alpha = alpha(tuning.window_alpha, |t, v| t.window_alpha = v, cx);
            let chrome_alpha = alpha(tuning.chrome_alpha, |t, v| t.chrome_alpha = v, cx);
            let panel_alpha = alpha(tuning.panel_alpha, |t, v| t.panel_alpha = v, cx);
            let radius = cx.new(|cx| {
                Slider::new(cx)
                    .value([current.radius.unwrap_or(APPKIT_BLUR_RADIUS)])
                    .min(0.)
                    .max(80.)
                    .step(1.)
                    .format(|v| format!("{v:.0}").into())
                    .value_width(READOUT_W)
                    .on_change(|values, window, _| set_blur(BlurTuning { radius: Some(values[0]), ..blur() }, window))
            });
            let material = cx.new(|cx| {
                Select::new("glass-material", cx)
                    .size(FieldSize::Sm)
                    .options(Material::ALL.map(|m| SelectOption::plain(m.name())))
                    .default_value(current.material.name())
                    .on_change(|value, window, _| {
                        if let Some(material) = Material::ALL.into_iter().find(|m| m.name() == value.as_ref()) {
                            set_blur(BlurTuning { material, ..blur() }, window);
                        }
                    })
            });
            let blending = cx.new(|cx| {
                Select::new("glass-blending", cx)
                    .size(FieldSize::Sm)
                    .options([Blending::BehindWindow, Blending::WithinWindow].map(|b| SelectOption::plain(b.name())))
                    .default_value(current.blending.name())
                    .on_change(|value, window, _| {
                        let blending =
                            if value.as_ref() == Blending::WithinWindow.name() { Blending::WithinWindow } else { Blending::BehindWindow };
                        set_blur(BlurTuning { blending, ..blur() }, window);
                    })
            });
            Self { window_alpha, chrome_alpha, panel_alpha, radius, material, blending }
        }

        fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            let (tuning, defaults) = (GlassTuning::default(), BlurTuning::default());
            Theme::set_glass_tuning(tuning, cx);
            set_blur(defaults, window);
            self.window_alpha.update(cx, |slider, cx| slider.set_value([tuning.window_alpha], cx));
            self.chrome_alpha.update(cx, |slider, cx| slider.set_value([tuning.chrome_alpha], cx));
            self.panel_alpha.update(cx, |slider, cx| slider.set_value([tuning.panel_alpha], cx));
            self.radius.update(cx, |slider, cx| slider.set_value([APPKIT_BLUR_RADIUS], cx));
            self.material.update(cx, |select, cx| select.set_value(Some(defaults.material.name().into()), cx));
            self.blending.update(cx, |select, cx| select.set_value(Some(defaults.blending.name().into()), cx));
            cx.notify();
        }
    }

    /// A label column and the control.
    fn row(label: &'static str, color: gpui::Hsla, control: impl IntoElement) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .min_h(px(28.))
            .child(div().w(px(LABEL_W)).flex_none().child(Text::new(label).size(TextSize::Sm).color(color)))
            .child(div().flex_1().min_w_0().flex().items_center().child(control))
    }

    fn heading(title: &'static str, theme: &Theme) -> AnyElement {
        div()
            .pt(px(4.))
            .child(Text::new(title).size(TextSize::Xs).weight(FontWeight::SEMIBOLD).color(theme.color.fg_subtle).mono().caps())
            .into_any_element()
    }

    impl Render for GlassPanel {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let theme = cx.theme();
            let muted = theme.color.fg_muted;
            let (glass, panel_glass, tuning) = (theme.glass, theme.panel_glass, theme.glass_tuning);
            // What the window fill really uses (the contrast guard may have raised the base).
            let effective: SharedString = if glass { format!("fill alpha {:.2}", theme.color.window.a).into() } else { "opaque".into() };
            // What the panels really use: the guard raises each face on its own (menu tray, popover, dialog).
            let panels = &theme.panels;
            let face_alpha = |depth: &horizon_core::depth::Depth| horizon_core::Panels::fill(depth).a;
            let panel_effective: SharedString = if panels.glass {
                format!("tray {:.2} · popover {:.2} · dialog {:.2}", face_alpha(&panels.tray), face_alpha(&panels.overlay), face_alpha(&panels.dialog))
                    .into()
            } else if panel_glass {
                "solid (reduced transparency)".into()
            } else {
                "solid".into()
            };
            let current = blur();
            let fills = [
                heading("Theme fills", theme),
                row(
                    "Glass",
                    muted,
                    Switch::new("glass-on").size(Size::Sm).checked(glass).on_change(|on, window, cx| KitchenSink::set_glass(*on, window, cx)),
                )
                .into_any_element(),
                row("Window alpha", muted, self.window_alpha.clone()).into_any_element(),
                row(
                    "Contrast guard",
                    muted,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(Switch::new("glass-guard").size(Size::Sm).checked(tuning.contrast_guard).on_change(|on, _, cx| {
                            Theme::set_glass_tuning(GlassTuning { contrast_guard: *on, ..cx.theme().glass_tuning }, cx);
                        }))
                        .child(Text::new(effective).size(TextSize::Sm).color(theme.color.fg_subtle).mono()),
                )
                .into_any_element(),
                row("Chrome alpha", muted, self.chrome_alpha.clone()).into_any_element(),
                row(
                    "Panel glass",
                    muted,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            Switch::new("glass-panels")
                                .size(Size::Sm)
                                .checked(panel_glass)
                                .on_change(|on, _, cx| Theme::set_panel_glass(*on, cx)),
                        )
                        .child(Text::new(panel_effective).size(TextSize::Sm).color(theme.color.fg_subtle).mono()),
                )
                .into_any_element(),
                row("Panel alpha", muted, self.panel_alpha.clone()).into_any_element(),
            ];
            let switch = |id: &'static str, checked: bool, set: fn(&mut BlurTuning, bool)| {
                Switch::new(id).size(Size::Sm).checked(checked).on_change(cx.listener(move |_, on: &bool, window, cx| {
                    let mut tuning = blur();
                    set(&mut tuning, *on);
                    set_blur(tuning, window);
                    cx.notify();
                }))
            };
            let appkit = [
                heading("AppKit blur view", cx.theme()),
                row("Material", muted, self.material.clone()).into_any_element(),
                row("Blending", muted, self.blending.clone()).into_any_element(),
                row("Desktop tint", muted, switch("glass-tint", current.desktop_tint, |t, on| t.desktop_tint = on)).into_any_element(),
                row("Saturation", muted, switch("glass-saturation", current.saturation, |t, on| t.saturation = on)).into_any_element(),
                row("Blur radius", muted, self.radius.clone()).into_any_element(),
            ];
            let actions = div()
                .flex()
                .gap(px(8.))
                .pt(px(4.))
                .child(Button::new("glass-reset", "Reset to defaults").size(Size::Sm).on_click(cx.listener(|this, _, window, cx| this.reset(window, cx))))
                .child(Button::new("glass-copy", "Copy values").size(Size::Sm).on_click(move |_, _, cx| {
                    let theme = cx.theme();
                    let text = snippet(theme.name, theme.glass, theme.panel_glass, theme.glass_tuning, blur());
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }));
            div().flex().flex_col().gap(px(6.)).children(fills).children(appkit).child(actions)
        }
    }
}

#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)]
mod macos {
    use super::BLUR;
    use objc::runtime::{BOOL, Class, NO, Object, Sel, YES};
    use objc::{class, msg_send, sel, sel_impl};
    use std::ffi::CStr;

    type Id = *mut Object;

    unsafe fn ns_string(text: &CStr) -> Id {
        unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] }
    }

    /// The window's `BlurredView`, if glass is on.
    pub(super) unsafe fn blur_view(window: &gpui::Window) -> Option<Id> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
        let view = handle.ns_view.as_ptr() as Id;
        unsafe {
            let ns_window: Id = msg_send![view, window];
            if ns_window.is_null() {
                return None;
            }
            let content: Id = msg_send![ns_window, contentView];
            let subviews: Id = msg_send![content, subviews];
            let count: usize = msg_send![subviews, count];
            (0..count).map(|ix| -> Id { msg_send![subviews, objectAtIndex: ix] }).find(|&view| (*view).class().name() == "BlurredView")
        }
    }

    /// Replaces `BlurredView`'s `updateLayer` with [`update_layer`], once.
    pub(super) unsafe fn install() {
        if super::INSTALLED.get() {
            return;
        }
        let Some(class) = Class::get("BlurredView") else { return };
        unsafe {
            let method = objc::runtime::class_getInstanceMethod(class, sel!(updateLayer)) as *mut objc::runtime::Method;
            if method.is_null() {
                return;
            }
            let imp: extern "C" fn(&Object, Sel) = update_layer;
            objc::runtime::method_setImplementation(method, std::mem::transmute::<extern "C" fn(&Object, Sel), objc::runtime::Imp>(imp));
        }
        super::INSTALLED.set(true);
    }

    /// `NSVisualEffectView`'s `updateLayer`, then GPUI's clean-up shaped by [`BLUR`].
    extern "C" fn update_layer(this: &Object, _: Sel) {
        let tuning = BLUR.get();
        // SAFETY: AppKit calls this on the main thread with a live `BlurredView`.
        unsafe {
            let _: () = msg_send![super(this, class!(NSVisualEffectView)), updateLayer];
            let layer: Id = msg_send![this, layer];
            if !layer.is_null() {
                tune_layer(layer, tuning.desktop_tint, tuning.saturation);
                if let Some(radius) = tuning.radius {
                    set_backdrop_radius(layer, radius);
                }
            }
        }
    }

    /// GPUI's `remove_layer_background` (gpui-pre-macos `window.rs:3776-3823`) with the tint and saturation steps
    /// optional.
    unsafe fn tune_layer(layer: Id, tint: bool, saturation: bool) {
        unsafe {
            let _: () = msg_send![layer, setBackgroundColor: std::ptr::null_mut::<Object>()];
            if (*layer).class().name() == "CAChameleonLayer" {
                let hidden: BOOL = if tint { NO } else { YES };
                let _: () = msg_send![layer, setHidden: hidden];
                return;
            }
            let filters: Id = msg_send![layer, filters];
            if !saturation && !filters.is_null() {
                let needle = ns_string(c"Saturat");
                let count: usize = msg_send![filters, count];
                let kept: Id = msg_send![class!(NSMutableArray), arrayWithCapacity: count];
                for ix in 0..count {
                    let filter: Id = msg_send![filters, objectAtIndex: ix];
                    let description: Id = msg_send![filter, description];
                    let hit: BOOL = msg_send![description, containsString: needle];
                    if hit == NO {
                        let _: () = msg_send![kept, addObject: filter];
                    }
                }
                let left: usize = msg_send![kept, count];
                if left != count {
                    let _: () = msg_send![layer, setFilters: kept];
                }
            }
            let sublayers: Id = msg_send![layer, sublayers];
            if !sublayers.is_null() {
                let count: usize = msg_send![sublayers, count];
                for ix in 0..count {
                    tune_layer(msg_send![sublayers, objectAtIndex: ix], tint, saturation);
                }
            }
        }
    }

    /// The first `CABackdropLayer` under `layer`.
    unsafe fn backdrop(layer: Id) -> Option<Id> {
        unsafe {
            if (*layer).class().name() == "CABackdropLayer" {
                return Some(layer);
            }
            let sublayers: Id = msg_send![layer, sublayers];
            if sublayers.is_null() {
                return None;
            }
            let count: usize = msg_send![sublayers, count];
            (0..count).find_map(|ix| backdrop(msg_send![sublayers, objectAtIndex: ix]))
        }
    }

    unsafe fn set_backdrop_radius(layer: Id, radius: f32) {
        unsafe {
            let Some(backdrop) = backdrop(layer) else { return };
            let value: Id = msg_send![class!(NSNumber), numberWithDouble: radius as f64];
            let _: () = msg_send![backdrop, setValue: value forKeyPath: ns_string(c"filters.gaussianBlur.inputRadius")];
        }
    }
}
