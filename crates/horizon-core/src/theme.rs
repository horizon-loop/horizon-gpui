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
use crate::depth::DepthSet;
use crate::tokens::{
    DARK, DURATION, Durations, FONT_MONO, FONT_MONO_FALLBACK, FONT_SANS, FONT_SANS_FALLBACK, LIGHT, Palette, RADIUS,
    Radius, SPACING_COMFORTABLE, SPACING_COMPACT, Spacing, TEXT, TextScale,
};
use gpui::{App, Global, Hsla, Rgba, SharedString};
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fonts {
    pub sans: SharedString,
    pub mono: SharedString,
}

#[derive(Clone, Debug)]
pub struct ThemeOptions {
    pub name: ThemeName,
    pub density: Density,
    pub reduced_motion: bool,
    pub fonts: Fonts,
    /// Glass: the window shows the blurred desktop (`WindowBackgroundAppearance::Blurred`) through translucent
    /// [`Colors::window`] and [`Colors::chrome`].
    pub glass: bool,
    /// How much the glass fills cover the desktop (used only with `glass`).
    pub glass_tuning: GlassTuning,
}

impl ThemeOptions {
    /// Comfortable density, motion on, preferred fonts, opaque window, default glass tuning.
    pub fn new(name: ThemeName) -> Self {
        Self {
            name,
            density: Density::Comfortable,
            reduced_motion: false,
            fonts: Fonts { sans: FONT_SANS.into(), mono: FONT_MONO.into() },
            glass: false,
            glass_tuning: GlassTuning::default(),
        }
    }

    pub fn glass(mut self, glass: bool) -> Self {
        self.glass = glass;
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

    pub fn reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = reduced_motion;
        self
    }
}

/// Coverage of the glass fills over the blurred desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassTuning {
    /// Base alpha of the `canvas` window fill (Zeron's frost alpha 0.8, `/tmp/zeron/crates/ui/src/theme.rs:795-813`).
    pub window_alpha: f32,
    /// Alpha of the `panel` veil that chrome (sidebar, title bar) adds over the window glass.
    pub chrome_alpha: f32,
    /// Raise `window_alpha` (in 5% steps towards opaque) until `fg` keeps WCAG 4.5:1 and `fg_muted` 3:1 over the
    /// worst desktop (white behind dark, black behind light). Off: `window_alpha` is used as is.
    pub contrast_guard: bool,
}

impl Default for GlassTuning {
    fn default() -> Self {
        Self { window_alpha: 0.8, chrome_alpha: 0.5, contrast_guard: true }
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

/// Every token resolved for one theme + density.
#[derive(Clone, Debug)]
pub struct Theme {
    pub name: ThemeName,
    pub density: Density,
    /// Paint-ready colours: the token palette plus the glass-dependent window fills.
    pub color: Colors,
    /// The same colours in OKLCH, for recipes that mix (`color::mix`, `color::alpha`, `depth.elevation_on`).
    pub oklch: Palette<Oklch>,
    pub depth: DepthSet,
    pub space: Spacing,
    pub radius: Radius,
    pub text: TextScale,
    pub font: Fonts,
    pub duration: Durations,
    pub reduced_motion: bool,
    /// The window shows the blurred desktop through [`Colors::window`] / [`Colors::chrome`].
    pub glass: bool,
    /// The glass fills' coverage (kept while glass is off, so turning it back on restores it).
    pub glass_tuning: GlassTuning,
}

impl Global for Theme {}

impl Theme {
    pub fn new(options: ThemeOptions) -> Self {
        let source = match options.name {
            ThemeName::Light => &LIGHT,
            ThemeName::Dark => &DARK,
        };
        let oklch = source.map(|token| parse(token).unwrap_or_else(|err| panic!("bad token: {err}")));
        Self {
            name: options.name,
            density: options.density,
            color: Colors::new(options.name, &oklch, options.glass.then_some(options.glass_tuning)),
            depth: DepthSet::new(options.name, &oklch),
            oklch,
            space: match options.density {
                Density::Comfortable => SPACING_COMFORTABLE,
                Density::Compact => SPACING_COMPACT,
            },
            radius: RADIUS,
            text: TEXT,
            font: options.fonts,
            duration: DURATION,
            reduced_motion: options.reduced_motion,
            glass: options.glass,
            glass_tuning: options.glass_tuning,
        }
    }

    /// Installs the theme as the app global, after registering the bundled static Inter and JetBrains Mono
    /// ([`crate::fonts`]). Memory fonts win over installed ones of the same family, so the fast static faces are used
    /// even where the variable Inter is installed. Families still missing (a custom `fonts` option) fall back to the
    /// system UI font / Menlo (GPUI would otherwise silently substitute Helvetica).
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
        cx.set_global(Theme::new(options));
    }

    /// The options this theme was built from.
    pub fn options(&self) -> ThemeOptions {
        ThemeOptions {
            name: self.name,
            density: self.density,
            reduced_motion: self.reduced_motion,
            fonts: self.font.clone(),
            glass: self.glass,
            glass_tuning: self.glass_tuning,
        }
    }

    /// Switches the active theme, keeping density, motion, fonts and glass (and its tuning), and redraws every window.
    pub fn set(name: ThemeName, cx: &mut App) {
        Self::replace(ThemeOptions { name, ..cx.theme().options() }, cx);
    }

    /// Turns glass on or off and redraws every window. The window itself must switch too:
    /// `window.set_background_appearance(WindowBackgroundAppearance::Blurred)` (or `Opaque`).
    pub fn set_glass(glass: bool, cx: &mut App) {
        Self::replace(cx.theme().options().glass(glass), cx);
    }

    /// Changes the glass fills' coverage and redraws every window (the colours change only while glass is on).
    pub fn set_glass_tuning(tuning: GlassTuning, cx: &mut App) {
        Self::replace(cx.theme().options().glass_tuning(tuning), cx);
    }

    fn replace(options: ThemeOptions, cx: &mut App) {
        cx.set_global(Theme::new(options));
        cx.refresh_windows();
    }
}

fn log_fallback(family: &str, fallback: &str) {
    eprintln!("horizon: font family `{family}` is not installed; using `{fallback}`");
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

    #[test]
    fn glass_tuning_without_guard_uses_alphas_as_is() {
        let tuning = GlassTuning { window_alpha: 0.35, chrome_alpha: 0.2, contrast_guard: false };
        for name in [ThemeName::Light, ThemeName::Dark] {
            let theme = Theme::new(ThemeOptions::new(name).glass(true).glass_tuning(tuning));
            assert_eq!(theme.color.window.a, 0.35);
            assert_eq!(theme.color.chrome.a, 0.2);
            // The guard raises a low base, and an opaque theme ignores the tuning.
            let guarded = Theme::new(ThemeOptions::new(name).glass(true).glass_tuning(GlassTuning { contrast_guard: true, ..tuning }));
            assert!(guarded.color.window.a > 0.35);
            let opaque = Theme::new(ThemeOptions::new(name).glass_tuning(tuning));
            assert_eq!((opaque.color.window.a, opaque.color.chrome.a), (1., 1.));
        }
    }
}
