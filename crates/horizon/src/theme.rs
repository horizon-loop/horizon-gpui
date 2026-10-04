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

use crate::color::{Oklch, parse};
use crate::depth::DepthSet;
use crate::tokens::{
    DARK, DURATION, Durations, FONT_MONO, FONT_MONO_FALLBACK, FONT_SANS, FONT_SANS_FALLBACK, LIGHT, Palette, RADIUS,
    Radius, SPACING_COMFORTABLE, SPACING_COMPACT, Spacing, TEXT, TextScale,
};
use gpui::{App, Global, Hsla, SharedString};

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
}

impl ThemeOptions {
    /// Comfortable density, motion on, preferred fonts.
    pub fn new(name: ThemeName) -> Self {
        Self {
            name,
            density: Density::Comfortable,
            reduced_motion: false,
            fonts: Fonts { sans: FONT_SANS.into(), mono: FONT_MONO.into() },
        }
    }
}

/// Every token resolved for one theme + density.
#[derive(Clone, Debug)]
pub struct Theme {
    pub name: ThemeName,
    pub density: Density,
    /// Paint-ready colours.
    pub color: Palette<Hsla>,
    /// The same colours in OKLCH, for recipes that mix (`color::mix`, `color::alpha`, `depth.elevation_on`).
    pub oklch: Palette<Oklch>,
    pub depth: DepthSet,
    pub space: Spacing,
    pub radius: Radius,
    pub text: TextScale,
    pub font: Fonts,
    pub duration: Durations,
    pub reduced_motion: bool,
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
            color: oklch.map(Oklch::to_hsla),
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

    /// Switches the active theme, keeping density, motion and fonts, and redraws every window.
    pub fn set(name: ThemeName, cx: &mut App) {
        let current = cx.theme();
        let options = ThemeOptions {
            name,
            density: current.density,
            reduced_motion: current.reduced_motion,
            fonts: current.font.clone(),
        };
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
