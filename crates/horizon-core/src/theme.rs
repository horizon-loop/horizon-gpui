//! The resolved theme (port of `horizon-ui-gpuix/src/theme/theme.ts`).
//!
//! # Why a `Global`
//! Components read the theme through `cx.theme()` ([`ActiveTheme`]), backed by a GPUI [`Global`]. That is how Zed
//! (`theme::ActiveTheme`) and gpui-component do it, and it fits GPUI's rendering model:
//! - `RenderOnce` components get `&mut App` in `render`, so a global is reachable everywhere without threading a
//!   `&Theme` through every builder (`Card::new(theme, ..)` would leak into every call site).
//! - A lookup is one `TypeId` map probe per component render; all colour math ran once in [`Theme::new`].
//! - Switching themes is `Theme::set(name, cx)`: it replaces the global and refreshes every window. Cached views
//!   re-render because a refresh invalidates the whole window; nothing needs to observe the theme.
//!
//! The React port's context provider has no GPUI equivalent: GPUI has no element-scoped context, so a subtree
//! override (the GPUIX `ForegroundContext`) becomes an explicit `color` argument on the component instead.

use crate::color::{Oklch, contrast, over, parse};
use crate::depth::{Depth, DepthSet, Paint};
use crate::tokens::{
    DARK, DURATION, Durations, FONT_MONO, FONT_MONO_FALLBACK, FONT_SANS, FONT_SANS_FALLBACK, INSET, INSET_LARGE,
    INSET_SMALL, Inset, LARGE_UNIT, LIGHT, Palette, RADIUS, RADIUS_LARGE, RADIUS_SMALL, Radius, SMALL_UNIT,
    SPACING_COMFORTABLE, SPACING_COMPACT, SPACING_LARGE_COMFORTABLE, SPACING_LARGE_COMPACT, SPACING_SMALL_COMFORTABLE,
    SPACING_SMALL_COMPACT, Spacing, TEXT, TEXT_LARGE, TEXT_SMALL, TextScale,
};
use gpui::{App, Global, Hsla, Pixels, Rgba, SharedString, px};
use std::cell::Cell;
use std::ops::Deref;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeName {
    Light,
    Dark,
}

impl ThemeName {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

/// Whole-UI size (web `HorizonProvider` `scale`, after macOS control sizes). Regular is today's geometry; small and
/// large change control heights, radii, spacing, icon boxes and the md (large: xs–md) text steps. Colours, depth and
/// motion are shared by every scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Scale {
    Small,
    #[default]
    Regular,
    Large,
}

impl Scale {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "small" => Some(Self::Small),
            "regular" => Some(Self::Regular),
            "large" => Some(Self::Large),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Regular => "regular",
            Self::Large => "large",
        }
    }

    /// The spacing unit relative to regular: 0.875 / 1 / 1.125 (web `unit` 3.5 / 4 / 4.5px).
    pub fn unit(self) -> f32 {
        match self {
            Self::Small => SMALL_UNIT,
            Self::Regular => 1.,
            Self::Large => LARGE_UNIT,
        }
    }

    /// `value` (a regular-scale spacing, padding, gap or icon size in px) at this scale, rounded to half a px.
    /// Regular returns `value` unchanged.
    pub fn apply(self, value: f32) -> f32 {
        match self {
            Self::Regular => value,
            scale => (value * scale.unit() * 2.).round() / 2.,
        }
    }
}

thread_local! {
    /// The installed theme's scale, for [`sp`]. Mirrors the `Theme` global (set wherever it is installed) so spacing
    /// literals need no `cx`; GPUI renders on the thread that owns the app.
    static SCALE: Cell<Scale> = const { Cell::new(Scale::Regular) };
}

/// A regular-scale spacing, padding, gap, margin or icon size in px, scaled by the active theme's [`Scale`]
/// (`.p(sp(8.))`: 8 regular, 7 small, 9 large). Write every padding, gap and margin literal through it.
#[inline]
pub fn sp(value: f32) -> Pixels {
    px(SCALE.with(Cell::get).apply(value))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fonts {
    pub sans: SharedString,
    pub mono: SharedString,
}

#[derive(Clone, Debug)]
pub struct ThemeOptions {
    pub name: ThemeName,
    pub density: Density,
    /// Whole-UI size; default regular.
    pub scale: Scale,
    pub reduced_motion: bool,
    pub fonts: Fonts,
    /// Glass: the window shows the blurred desktop (`WindowBackgroundAppearance::Blurred`) through translucent
    /// [`Colors::window`] and [`Colors::chrome`].
    pub glass: bool,
    /// Panel glass: floating panels (menus, select and combobox lists, popovers, hover cards, tooltips, the command
    /// palette, dialogs and sheets) get translucent faces ([`Panels`]). Independent of `glass`; off by default.
    pub panel_glass: bool,
    /// How much the glass fills cover the desktop (used only with `glass` / `panel_glass`).
    pub glass_tuning: GlassTuning,
    /// The system's "Reduce transparency" (macOS Accessibility → Display): window and panel glass resolve to their
    /// solid fills. [`Theme::init`] ORs in the system setting; [`Theme::set_reduced_transparency`] changes it later.
    pub reduced_transparency: bool,
}

impl ThemeOptions {
    /// Comfortable density, motion on, preferred fonts, opaque window and panels, default glass tuning.
    pub fn new(name: ThemeName) -> Self {
        Self {
            name,
            density: Density::Comfortable,
            scale: Scale::Regular,
            reduced_motion: false,
            fonts: Fonts { sans: FONT_SANS.into(), mono: FONT_MONO.into() },
            glass: false,
            panel_glass: false,
            glass_tuning: GlassTuning::default(),
            reduced_transparency: false,
        }
    }

    pub fn glass(mut self, glass: bool) -> Self {
        self.glass = glass;
        self
    }

    pub fn panel_glass(mut self, panel_glass: bool) -> Self {
        self.panel_glass = panel_glass;
        self
    }

    pub fn reduced_transparency(mut self, reduced_transparency: bool) -> Self {
        self.reduced_transparency = reduced_transparency;
        self
    }

    pub fn glass_tuning(mut self, tuning: GlassTuning) -> Self {
        self.glass_tuning = tuning;
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.density = density;
        self
    }

    pub fn scale(mut self, scale: Scale) -> Self {
        self.scale = scale;
        self
    }

    pub fn reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = reduced_motion;
        self
    }
}

/// Coverage of the glass fills: the window's over the blurred desktop, the panels' over whatever lies under them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassTuning {
    /// Base alpha of the `canvas` window fill (Zeron's frost alpha 0.8, `/tmp/zeron/crates/ui/src/theme.rs:795-813`).
    pub window_alpha: f32,
    /// Alpha of the `panel` veil that chrome (sidebar, title bar) adds over the window glass.
    pub chrome_alpha: f32,
    /// Base alpha of the floating panels' faces under panel glass ([`Panels`]). Nothing blurs what is under a panel
    /// (GPUI has no backdrop blur), so this sits above horizon-zgx's in-window panels (0.80 dark / 0.84 light, which a
    /// backdrop blur backs).
    pub panel_alpha: f32,
    /// Raise `window_alpha` (in 5% steps towards opaque) until `fg` keeps WCAG 4.5:1 and `fg_muted` 3:1 over the
    /// worst desktop (white behind dark, black behind light), and each panel's alpha until its text keeps them over
    /// solid black and white. Off: the alphas are used as is.
    pub contrast_guard: bool,
}

impl Default for GlassTuning {
    fn default() -> Self {
        Self { window_alpha: 0.8, chrome_alpha: 0.5, panel_alpha: 0.85, contrast_guard: true }
    }
}

/// Paint-ready colours: every token of the [`Palette`] (`theme.color.fg`, through `Deref`) plus the two app-level
/// fills that depend on glass. The web library has no window tokens: its root is `bg-hz-canvas` and the AppFrame
/// side panels `bg-hz-panel`, which is what the opaque values are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    /// The window's root fill (behind the content pane). Opaque: `canvas`. Glass: `canvas` at
    /// [`GlassTuning::window_alpha`], so the blurred desktop shows through; with the contrast guard its alpha is raised
    /// until `fg` and `fg-muted` stay readable over the worst desktop (white behind dark, black behind light).
    pub window: Hsla,
    /// Sidebar and title-bar fill, painted **over** [`Colors::window`]. Opaque: `panel` (covers the root). Glass: a
    /// translucent `panel` veil, so the chrome reads as its own lighter plane of the same glass.
    pub chrome: Hsla,
    palette: Palette<Hsla>,
}

impl Deref for Colors {
    type Target = Palette<Hsla>;

    #[inline]
    fn deref(&self) -> &Palette<Hsla> {
        &self.palette
    }
}

/// The lowest coverage >= `base` (in 5% steps) at which `fg` keeps WCAG 4.5:1 and `fg_muted` 3:1 over `tint`
/// composited on `backdrop`.
fn glass_alpha(tint: Rgba, fg: Rgba, fg_muted: Rgba, backdrop: Rgba, base: f32) -> f32 {
    (0..=20)
        .map(|step| base + (1. - base) * step as f32 / 20.)
        .find(|&a| {
            let fill = over(Rgba { a, ..tint }, backdrop);
            contrast(fg, fill) >= 4.5 && contrast(fg_muted, fill) >= 3.
        })
        .unwrap_or(1.)
}

impl Colors {
    fn new(name: ThemeName, oklch: &Palette<Oklch>, glass: Option<GlassTuning>) -> Self {
        let palette = oklch.map(Oklch::to_hsla);
        let (window, chrome) = match glass {
            Some(tuning) => {
                let rgba = |c: Oklch| c.to_rgba();
                // The worst desktop behind the glass: the one closest to the text colour.
                let backdrop = match name {
                    ThemeName::Light => Rgba { r: 0., g: 0., b: 0., a: 1. },
                    ThemeName::Dark => Rgba { r: 1., g: 1., b: 1., a: 1. },
                };
                let a = if tuning.contrast_guard {
                    glass_alpha(rgba(oklch.canvas), rgba(oklch.fg), rgba(oklch.fg_muted), backdrop, tuning.window_alpha)
                } else {
                    tuning.window_alpha
                };
                (palette.canvas.opacity(a), palette.panel.opacity(tuning.chrome_alpha))
            }
            None => (palette.canvas, palette.panel),
        };
        Self { window, chrome, palette }
    }
}

/// The floating panels' looks. Without panel glass they are the library's recipes: `tray` = `depth.tray` (menus,
/// select / combobox / tag lists, the command palette), `overlay` = `depth.elevation[3]` (popovers, hover cards, the
/// model picker), `tooltip` = elevation 3 on the `tooltip` fill, `dialog` = `depth.elevation[4]` (dialogs, sheets),
/// `dialog_footer` = `panel`.
///
/// With panel glass ([`ThemeOptions::panel_glass`], unless transparency is reduced) each face, its edges and the
/// footer are their solid colours at [`GlassTuning::panel_alpha`], raised per panel by the contrast guard; rings and
/// drops stay, and [`crate::Surface::panel`] paints them around the translucent face. GPUI 0.3.7 has no backdrop
/// blur, so a glass panel tints what lies under it without blurring it: over window glass that is the desktop the
/// window material already blurs, over the app's own content it is that content, sharp (horizon-zgx blurs it with
/// `backdrop_blur`; see `docs/glass.md` for the path to that here).
#[derive(Clone, Debug, PartialEq)]
pub struct Panels {
    /// The faces are translucent (panel glass on, transparency not reduced).
    pub glass: bool,
    pub tray: Depth,
    pub overlay: Depth,
    pub tooltip: Depth,
    pub dialog: Depth,
    pub dialog_footer: Hsla,
}

/// `depth` with its face and edges at `a` of their opacity; ring and drops as they are.
fn glass_depth(depth: &Depth, a: f32) -> Depth {
    let fade = |c: Hsla| c.opacity(a);
    let face = match depth.face {
        Paint::Solid(color) => Paint::Solid(fade(color)),
        Paint::Vertical { top, bottom, end } => Paint::Vertical { top: fade(top), bottom: fade(bottom), end },
        split @ Paint::Split { .. } => split,
    };
    Depth { face, edge_top: fade(depth.edge_top), edge_bottom: fade(depth.edge_bottom), ..depth.clone() }
}

/// The lowest coverage >= `base` (in 5% steps) at which every `(ink, ratio)` keeps its WCAG ratio over each of
/// `faces` composited on solid black and on solid white: nothing blurs what is under a panel, so its worst backdrop is
/// a flat dark or light area of the app (or the desktop).
fn panel_alpha(faces: &[Rgba], inks: &[(Rgba, f32)], base: f32) -> f32 {
    let backdrops = [Rgba { r: 0., g: 0., b: 0., a: 1. }, Rgba { r: 1., g: 1., b: 1., a: 1. }];
    (0..=20)
        .map(|step| base + (1. - base) * step as f32 / 20.)
        .find(|&a| {
            faces.iter().all(|&face| {
                backdrops.iter().all(|&backdrop| {
                    let fill = over(Rgba { a, ..face }, backdrop);
                    inks.iter().all(|&(ink, ratio)| contrast(ink, fill) >= ratio)
                })
            })
        })
        .unwrap_or(1.)
}

impl Panels {
    fn new(oklch: &Palette<Oklch>, depth: &DepthSet, glass: Option<GlassTuning>) -> Self {
        let (tray, overlay, dialog) = (depth.tray.clone(), depth.elevation[3].clone(), depth.elevation[4].clone());
        let tooltip = depth.elevation_on(3, oklch.tooltip);
        let Some(tuning) = glass else {
            return Self { glass: false, tray, overlay, tooltip, dialog, dialog_footer: oklch.panel.to_hsla() };
        };
        let rgba = |c: Oklch| c.to_rgba();
        let body = [(rgba(oklch.fg), 4.5), (rgba(oklch.fg_muted), 3.)];
        let alpha = |faces: &[Oklch], inks: &[(Rgba, f32)]| {
            if tuning.contrast_guard {
                panel_alpha(&faces.iter().map(|&c| rgba(c)).collect::<Vec<_>>(), inks, tuning.panel_alpha)
            } else {
                tuning.panel_alpha
            }
        };
        // The footer bar lies on the dialog; guarding it alone covers both (they stack to more coverage).
        let dialog_alpha = alpha(&[oklch.dialog, oklch.panel], &body);
        Self {
            glass: true,
            tray: glass_depth(&tray, alpha(&[oklch.tray_top, oklch.tray_bot], &body)),
            overlay: glass_depth(&overlay, alpha(&[oklch.overlay], &body)),
            tooltip: glass_depth(&tooltip, alpha(&[oklch.tooltip], &[(rgba(oklch.tooltip_fg), 4.5)])),
            dialog: glass_depth(&dialog, dialog_alpha),
            dialog_footer: oklch.panel.to_hsla().opacity(dialog_alpha),
        }
    }

    /// A solid face's colour (the popover arrow's fill).
    pub fn fill(depth: &Depth) -> Hsla {
        match depth.face {
            Paint::Solid(color) => color,
            Paint::Vertical { bottom, .. } => bottom,
            Paint::Split { left, .. } => left.0,
        }
    }
}

/// Every token resolved for one theme + density + scale.
#[derive(Clone, Debug)]
pub struct Theme {
    pub name: ThemeName,
    pub density: Density,
    pub scale: Scale,
    /// Paint-ready colours: the token palette plus the glass-dependent window fills.
    pub color: Colors,
    /// The same colours in OKLCH, for recipes that mix (`color::mix`, `color::alpha`, `depth.elevation_on`).
    pub oklch: Palette<Oklch>,
    pub depth: DepthSet,
    /// The floating panels' looks (solid, or glass with panel glass on).
    pub panels: Panels,
    pub space: Spacing,
    pub radius: Radius,
    /// Menu and list tray padding (`radius.tray = radius.key + inset.tray_pad`).
    pub inset: Inset,
    pub text: TextScale,
    pub font: Fonts,
    pub duration: Durations,
    pub reduced_motion: bool,
    /// The window shows the blurred desktop through [`Colors::window`] / [`Colors::chrome`] (the switch as set: with
    /// `reduced_transparency` the fills stay solid).
    pub glass: bool,
    /// Panel glass as set; [`Panels::glass`] says whether it is in force.
    pub panel_glass: bool,
    /// The glass fills' coverage (kept while glass is off, so turning it back on restores it).
    pub glass_tuning: GlassTuning,
    /// Window and panel glass resolve to solid fills.
    pub reduced_transparency: bool,
}

impl Global for Theme {}

impl Theme {
    pub fn new(options: ThemeOptions) -> Self {
        let source = match options.name {
            ThemeName::Light => &LIGHT,
            ThemeName::Dark => &DARK,
        };
        let oklch = source.map(|token| parse(token).unwrap_or_else(|err| panic!("bad token: {err}")));
        let transparent = !options.reduced_transparency;
        let depth = DepthSet::new(options.name, &oklch);
        Self {
            name: options.name,
            density: options.density,
            scale: options.scale,
            color: Colors::new(options.name, &oklch, (options.glass && transparent).then_some(options.glass_tuning)),
            panels: Panels::new(&oklch, &depth, (options.panel_glass && transparent).then_some(options.glass_tuning)),
            depth,
            oklch,
            space: match (options.scale, options.density) {
                (Scale::Small, Density::Comfortable) => SPACING_SMALL_COMFORTABLE,
                (Scale::Small, Density::Compact) => SPACING_SMALL_COMPACT,
                (Scale::Regular, Density::Comfortable) => SPACING_COMFORTABLE,
                (Scale::Regular, Density::Compact) => SPACING_COMPACT,
                (Scale::Large, Density::Comfortable) => SPACING_LARGE_COMFORTABLE,
                (Scale::Large, Density::Compact) => SPACING_LARGE_COMPACT,
            },
            radius: match options.scale {
                Scale::Small => RADIUS_SMALL,
                Scale::Regular => RADIUS,
                Scale::Large => RADIUS_LARGE,
            },
            inset: match options.scale {
                Scale::Small => INSET_SMALL,
                Scale::Regular => INSET,
                Scale::Large => INSET_LARGE,
            },
            text: match options.scale {
                Scale::Small => TEXT_SMALL,
                Scale::Regular => TEXT,
                Scale::Large => TEXT_LARGE,
            },
            font: options.fonts,
            duration: DURATION,
            reduced_motion: options.reduced_motion,
            glass: options.glass,
            panel_glass: options.panel_glass,
            glass_tuning: options.glass_tuning,
            reduced_transparency: options.reduced_transparency,
        }
    }

    /// Installs the theme as the app global, after registering the bundled static Inter and JetBrains Mono
    /// ([`crate::fonts`]). Memory fonts win over installed ones of the same family, so the fast static faces are used
    /// even where the variable Inter is installed. Families still missing (a custom `fonts` option) fall back to the
    /// system UI font / Menlo (GPUI would otherwise silently substitute Helvetica). The system's "Reduce transparency"
    /// is read once here (macOS; not under GPUI's test scheduler) and ORed into `reduced_transparency`.
    pub fn init(mut options: ThemeOptions, cx: &mut App) {
        if let Err(err) = crate::fonts::register(cx) {
            eprintln!("horizon: could not register bundled fonts: {err:#}");
        }
        let installed = cx.text_system().all_font_names();
        let has = |family: &str| installed.iter().any(|name| name == family);
        if !has(&options.fonts.sans) {
            log_fallback(&options.fonts.sans, FONT_SANS_FALLBACK);
            options.fonts.sans = FONT_SANS_FALLBACK.into();
        }
        if !has(&options.fonts.mono) {
            log_fallback(&options.fonts.mono, FONT_MONO_FALLBACK);
            options.fonts.mono = FONT_MONO_FALLBACK.into();
        }
        options.reduced_transparency |= system_reduces_transparency(cx);
        Theme::install(Theme::new(options), cx);
    }

    /// The options this theme was built from.
    pub fn options(&self) -> ThemeOptions {
        ThemeOptions {
            name: self.name,
            density: self.density,
            scale: self.scale,
            reduced_motion: self.reduced_motion,
            fonts: self.font.clone(),
            glass: self.glass,
            panel_glass: self.panel_glass,
            glass_tuning: self.glass_tuning,
            reduced_transparency: self.reduced_transparency,
        }
    }

    /// `value` (a regular-scale spacing in px) at this theme's scale; see [`sp`].
    pub fn sp(&self, value: f32) -> Pixels {
        px(self.scale.apply(value))
    }

    /// Switches the whole-UI size, keeping everything else, and redraws every window. Overlays, popovers and
    /// tooltips read the same theme, so they follow.
    pub fn set_scale(scale: Scale, cx: &mut App) {
        Self::replace(cx.theme().options().scale(scale), cx);
    }

    /// Installs `theme` as the app global (and the scale [`sp`] reads).
    fn install(theme: Theme, cx: &mut App) {
        SCALE.with(|cell| cell.set(theme.scale));
        cx.set_global(theme);
    }

    /// Switches the active theme, keeping density, scale, motion, fonts and glass (and its tuning), and redraws every window.
    pub fn set(name: ThemeName, cx: &mut App) {
        Self::replace(ThemeOptions { name, ..cx.theme().options() }, cx);
    }

    /// Turns glass on or off and redraws every window. The window itself must switch too:
    /// `window.set_background_appearance(WindowBackgroundAppearance::Blurred)` (or `Opaque`).
    pub fn set_glass(glass: bool, cx: &mut App) {
        Self::replace(cx.theme().options().glass(glass), cx);
    }

    /// Turns panel glass (translucent floating panels, [`Panels`]) on or off and redraws every window.
    pub fn set_panel_glass(panel_glass: bool, cx: &mut App) {
        Self::replace(cx.theme().options().panel_glass(panel_glass), cx);
    }

    /// Changes the glass fills' coverage and redraws every window (the colours change only while glass is on).
    pub fn set_glass_tuning(tuning: GlassTuning, cx: &mut App) {
        Self::replace(cx.theme().options().glass_tuning(tuning), cx);
    }

    /// Follows a change of the system's "Reduce transparency" (or forces it): window and panel glass resolve to their
    /// solid fills while it is on. Redraws every window.
    pub fn set_reduced_transparency(reduced: bool, cx: &mut App) {
        Self::replace(cx.theme().options().reduced_transparency(reduced), cx);
    }

    fn replace(options: ThemeOptions, cx: &mut App) {
        Theme::install(Theme::new(options), cx);
        cx.refresh_windows();
    }
}

fn log_fallback(family: &str, fallback: &str) {
    eprintln!("horizon: font family `{family}` is not installed; using `{fallback}`");
}

/// The system's "Reduce transparency" (macOS `NSWorkspace.accessibilityDisplayShouldReduceTransparency`). Not asked
/// under GPUI's test scheduler (tests and headless shots stay deterministic) nor on other platforms.
fn system_reduces_transparency(cx: &App) -> bool {
    cx.background_executor().scheduler_executor().scheduler().as_test().is_none() && platform_reduces_transparency()
}

#[cfg(target_os = "macos")]
fn platform_reduces_transparency() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
}

#[cfg(not(target_os = "macos"))]
fn platform_reduces_transparency() -> bool {
    false
}

/// `cx.theme()` on anything that derefs to [`App`] (`App`, `Context<V>`).
pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    #[inline]
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bits(c: Hsla) -> [u32; 4] {
        [c.h.to_bits(), c.s.to_bits(), c.l.to_bits(), c.a.to_bits()]
    }

    /// The default tuning reproduces the fills of the former fixed constants (window base 0.8 raised by the
    /// contrast guard, chrome 0.5) bit for bit, in both themes.
    #[test]
    fn default_glass_tuning_matches_former_constants() {
        for name in [ThemeName::Light, ThemeName::Dark] {
            let theme = Theme::new(ThemeOptions::new(name).glass(true));
            let oklch = &theme.oklch;
            let palette = oklch.map(Oklch::to_hsla);
            let rgba = |c: Oklch| c.to_rgba();
            let backdrop = match name {
                ThemeName::Light => Rgba { r: 0., g: 0., b: 0., a: 1. },
                ThemeName::Dark => Rgba { r: 1., g: 1., b: 1., a: 1. },
            };
            let a = glass_alpha(rgba(oklch.canvas), rgba(oklch.fg), rgba(oklch.fg_muted), backdrop, 0.8);
            assert_eq!(bits(theme.color.window), bits(palette.canvas.opacity(a)), "{name:?} window");
            assert_eq!(bits(theme.color.chrome), bits(palette.panel.opacity(0.5)), "{name:?} chrome");
            assert_eq!(theme.color, Colors::new(name, oklch, Some(GlassTuning::default())));
        }
    }

    /// Every scale keeps menu highlights concentric (tray radius = key radius + tray padding), regular keeps today's
    /// geometry, and spacing rounds to half a px of the web unit (3.5 / 4.5px).
    #[test]
    fn scales_keep_trays_concentric_and_regular_unchanged() {
        for scale in [Scale::Small, Scale::Regular, Scale::Large] {
            let theme = Theme::new(ThemeOptions::new(ThemeName::Light).scale(scale));
            assert_eq!(theme.radius.tray, theme.radius.key + theme.inset.tray_pad, "{scale:?}");
        }
        let regular = Theme::new(ThemeOptions::new(ThemeName::Light).density(Density::Compact));
        assert_eq!((regular.space, regular.radius, regular.text), (SPACING_COMPACT, RADIUS, TEXT));
        assert_eq!([2., 8., 16.].map(|v| Scale::Small.apply(v)), [2., 7., 14.]);
        assert_eq!([2., 8., 16.].map(|v| Scale::Large.apply(v)), [2.5, 9., 18.]);
        assert_eq!(Scale::Regular.apply(13.), 13.);
    }

    #[test]
    fn glass_tuning_without_guard_uses_alphas_as_is() {
        let tuning = GlassTuning { window_alpha: 0.35, chrome_alpha: 0.2, panel_alpha: 0.3, contrast_guard: false };
        for name in [ThemeName::Light, ThemeName::Dark] {
            let theme = Theme::new(ThemeOptions::new(name).glass(true).glass_tuning(tuning));
            assert_eq!(theme.color.window.a, 0.35);
            assert_eq!(theme.color.chrome.a, 0.2);
            // The guard raises a low base, and an opaque theme ignores the tuning.
            let guarded = Theme::new(ThemeOptions::new(name).glass(true).glass_tuning(GlassTuning { contrast_guard: true, ..tuning }));
            assert!(guarded.color.window.a > 0.35);
            let opaque = Theme::new(ThemeOptions::new(name).glass_tuning(tuning));
            assert_eq!((opaque.color.window.a, opaque.color.chrome.a), (1., 1.));
            // Panels take their alpha as is too, and the guard raises it.
            let panels = Theme::new(ThemeOptions::new(name).panel_glass(true).glass_tuning(tuning)).panels;
            assert_eq!(Panels::fill(&panels.overlay).a, 0.3);
            let guarded = Theme::new(ThemeOptions::new(name).panel_glass(true).glass_tuning(GlassTuning { contrast_guard: true, ..tuning }));
            assert!(Panels::fill(&guarded.panels.overlay).a > 0.3);
        }
    }

    /// Panel glass off keeps every panel on the library's recipe, so default rendering is unchanged.
    #[test]
    fn solid_panels_are_the_library_recipes() {
        for name in [ThemeName::Light, ThemeName::Dark] {
            let theme = Theme::new(ThemeOptions::new(name).glass(true));
            let (depth, panels) = (&theme.depth, &theme.panels);
            assert!(!panels.glass);
            assert_eq!(panels.tray, depth.tray);
            assert_eq!(panels.overlay, depth.elevation[3]);
            assert_eq!(panels.tooltip, depth.elevation_on(3, theme.oklch.tooltip));
            assert_eq!(panels.dialog, depth.elevation[4]);
            assert_eq!(bits(panels.dialog_footer), bits(theme.color.panel));
            assert_eq!(Panels::fill(&panels.overlay), theme.color.overlay, "the popover arrow keeps its fill");
        }
    }

    /// Panel glass makes faces and edges translucent (at least the base alpha), keeps rings and drops, and keeps the
    /// panel text readable over solid black and white.
    #[test]
    fn glass_panels_are_translucent_and_readable() {
        for name in [ThemeName::Light, ThemeName::Dark] {
            let theme = Theme::new(ThemeOptions::new(name).panel_glass(true));
            let (o, panels) = (&theme.oklch, &theme.panels);
            assert!(panels.glass);
            let body = vec![(o.fg, 4.5), (o.fg_muted, 3.)];
            let cases = [
                (&panels.tray, &theme.depth.tray, vec![o.tray_top, o.tray_bot], body.clone()),
                (&panels.overlay, &theme.depth.elevation[3], vec![o.overlay], body.clone()),
                (&panels.dialog, &theme.depth.elevation[4], vec![o.dialog, o.panel], body),
                (&panels.tooltip, &theme.depth.elevation_on(3, o.tooltip), vec![o.tooltip], vec![(o.tooltip_fg, 4.5)]),
            ];
            for (glass, solid, faces, inks) in cases {
                let a = Panels::fill(glass).a;
                assert!(glass.translucent() && a >= GlassTuning::default().panel_alpha && a < 1., "{name:?} alpha {a}");
                assert_eq!((glass.ring, &glass.shadow, &glass.tight), (solid.ring, &solid.shadow, &solid.tight));
                assert_eq!(glass.edge_bottom.a, solid.edge_bottom.a * a);
                for face in faces {
                    for backdrop in [Rgba { r: 0., g: 0., b: 0., a: 1. }, Rgba { r: 1., g: 1., b: 1., a: 1. }] {
                        let seen = over(Rgba { a, ..face.to_rgba() }, backdrop);
                        for (ink, ratio) in &inks {
                            assert!(contrast(ink.to_rgba(), seen) >= *ratio, "{name:?} {face:?} at {a} over {backdrop:?}");
                        }
                    }
                }
            }
            assert_eq!(panels.dialog_footer.a, Panels::fill(&panels.dialog).a);
        }
    }

    /// Reduced transparency resolves window and panel glass to their solid fills, keeping the switches as set.
    #[test]
    fn reduced_transparency_turns_glass_solid() {
        for name in [ThemeName::Light, ThemeName::Dark] {
            let reduced = Theme::new(ThemeOptions::new(name).glass(true).panel_glass(true).reduced_transparency(true));
            let solid = Theme::new(ThemeOptions::new(name));
            assert_eq!((reduced.color, &reduced.panels), (solid.color, &solid.panels));
            assert!(reduced.glass && reduced.panel_glass);
            assert!(reduced.options().reduced_transparency, "kept across theme switches");
        }
    }
}
