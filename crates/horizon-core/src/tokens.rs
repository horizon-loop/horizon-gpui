//! Design tokens ported verbatim from `horizon-ui-gpuix/src/theme/tokens.ts` (itself verbatim from the web
//! `horizon-ui/src/tokens/tokens.ts`). Colours stay OKLCH strings here; [`crate::theme::Theme`] parses them once
//! at load (see [`crate::color`]) so colour-mix recipes in [`crate::depth`] run in OKLCH like CSS `color-mix()`.

/// Declares `Palette<T>` with one field per colour token, plus name lookup by the CSS token name.
macro_rules! palette {
    ($($field:ident = $name:literal),* $(,)?) => {
        /// One value per colour token. `Palette<&str>` holds the source OKLCH strings, `Palette<Oklch>` the parsed
        /// values, `Palette<Hsla>` what elements paint with.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Palette<T> {
            $(pub $field: T,)*
        }

        impl<T: Copy> Palette<T> {
            /// Token names as written in CSS (`fg-muted`), in declaration order.
            pub const NAMES: &'static [&'static str] = &[$($name),*];

            pub fn map<U>(&self, mut f: impl FnMut(T) -> U) -> Palette<U> {
                Palette { $($field: f(self.$field),)* }
            }

            /// Looks a token up by its CSS name (`"cat-3"`, `"fg-muted"`).
            pub fn get(&self, name: &str) -> Option<T> {
                match name {
                    $($name => Some(self.$field),)*
                    _ => None,
                }
            }
        }
    };
}

palette! {
    canvas = "canvas",
    panel = "panel",
    surface = "surface",
    raised = "raised",
    overlay = "overlay",
    dialog = "dialog",
    inset = "inset",
    field = "field",
    fg = "fg",
    fg_muted = "fg-muted",
    fg_subtle = "fg-subtle",
    fg_disabled = "fg-disabled",
    fg_on_accent = "fg-on-accent",
    ink = "ink",
    on_ink = "on-ink",
    on_fill = "on-fill",
    line = "line",
    line_strong = "line-strong",
    line_soft = "line-soft",
    hover = "hover",
    hover_2 = "hover-2",
    pressed = "pressed",
    selected = "selected",
    selected_inactive = "selected-inactive",
    focus_ring = "focus-ring",
    key_top = "key-top",
    key_bot = "key-bot",
    key_ring = "key-ring",
    key_down = "key-down",
    tray_top = "tray-top",
    tray_bot = "tray-bot",
    well = "well",
    live = "live",
    accent = "accent",
    accent_hover = "accent-hover",
    accent_solid = "accent-solid",
    accent_tint = "accent-tint",
    accent_fg = "accent-fg",
    success = "success",
    success_tint = "success-tint",
    success_fg = "success-fg",
    warning = "warning",
    warning_tint = "warning-tint",
    warning_fg = "warning-fg",
    danger = "danger",
    danger_solid = "danger-solid",
    danger_tint = "danger-tint",
    danger_fg = "danger-fg",
    info = "info",
    info_tint = "info-tint",
    info_fg = "info-fg",
    cat_1 = "cat-1",
    cat_2 = "cat-2",
    cat_3 = "cat-3",
    cat_4 = "cat-4",
    cat_5 = "cat-5",
    cat_6 = "cat-6",
    cat_7 = "cat-7",
    cat_8 = "cat-8",
    syn_keyword = "syn-keyword",
    syn_string = "syn-string",
    syn_number = "syn-number",
    syn_comment = "syn-comment",
    syn_doc = "syn-doc",
    syn_function = "syn-function",
    syn_type = "syn-type",
    syn_constant = "syn-constant",
    syn_field = "syn-field",
    syn_annotation = "syn-annotation",
    syn_operator = "syn-operator",
    syn_tag = "syn-tag",
    ai_1 = "ai-1",
    ai_2 = "ai-2",
    ai_3 = "ai-3",
    ai_text_1 = "ai-text-1",
    ai_text_2 = "ai-text-2",
    ai_text_3 = "ai-text-3",
    vcs_added = "vcs-added",
    vcs_modified = "vcs-modified",
    vcs_deleted = "vcs-deleted",
    vcs_conflict = "vcs-conflict",
    tooltip = "tooltip",
    tooltip_fg = "tooltip-fg",
    caret_row = "caret-row",
    selection_text = "selection-text",
    scrim = "scrim",
}

/// Light theme colours.
pub const LIGHT: Palette<&str> = Palette {
    canvas: "oklch(96.4% 0.002 264)",
    panel: "oklch(98.4% 0.0015 264)",
    surface: "oklch(100% 0 0)",
    raised: "oklch(100% 0 0)",
    overlay: "oklch(100% 0 0)",
    dialog: "oklch(100% 0 0)",
    inset: "oklch(96.6% 0.002 264)",
    field: "oklch(96.3% 0.002 264)",
    fg: "oklch(23% 0.006 264)",
    fg_muted: "oklch(47% 0.008 264)",
    fg_subtle: "oklch(53% 0.007 264)",
    fg_disabled: "oklch(74% 0.005 264)",
    fg_on_accent: "oklch(99% 0 0)",
    ink: "oklch(22% 0.006 264)",
    on_ink: "oklch(98.5% 0 0)",
    on_fill: "oklch(14% 0.006 264)",
    line: "oklch(93.2% 0.003 264)",
    line_strong: "oklch(89% 0.004 264)",
    line_soft: "oklch(95.4% 0.002 264)",
    hover: "oklch(23% 0.01 264 / 0.045)",
    hover_2: "oklch(23% 0.01 264 / 0.075)",
    pressed: "oklch(23% 0.01 264 / 0.1)",
    selected: "oklch(23% 0.01 264 / 0.12)",
    selected_inactive: "oklch(23% 0.01 264 / 0.04)",
    focus_ring: "oklch(62% 0.18 256)",
    key_top: "oklch(100% 0 0)",
    key_bot: "oklch(97.2% 0.002 264)",
    key_ring: "oklch(23% 0.01 264 / 0.08)",
    key_down: "oklch(93.4% 0.003 264)",
    tray_top: "oklch(99.2% 0.001 264)",
    tray_bot: "oklch(96.6% 0.002 264)",
    well: "oklch(94% 0.003 264)",
    live: "oklch(75% 0.17 150)",
    accent: "oklch(62% 0.19 254)",
    accent_hover: "oklch(57% 0.19 254)",
    accent_solid: "oklch(51% 0.19 254)",
    accent_tint: "oklch(95.6% 0.025 254)",
    accent_fg: "oklch(48% 0.17 254)",
    success: "oklch(62% 0.15 152)",
    success_tint: "oklch(95.8% 0.03 152)",
    success_fg: "oklch(45% 0.12 152)",
    warning: "oklch(75% 0.16 70)",
    warning_tint: "oklch(96.4% 0.04 80)",
    warning_fg: "oklch(51% 0.13 60)",
    danger: "oklch(61% 0.2 25)",
    danger_solid: "oklch(52% 0.2 25)",
    danger_tint: "oklch(95.8% 0.025 25)",
    danger_fg: "oklch(49% 0.18 25)",
    info: "oklch(64% 0.12 230)",
    info_tint: "oklch(95.8% 0.022 230)",
    info_fg: "oklch(46% 0.1 230)",
    cat_1: "oklch(62% 0.16 256)",
    cat_2: "oklch(60% 0.18 295)",
    cat_3: "oklch(66% 0.19 350)",
    cat_4: "oklch(70% 0.16 50)",
    cat_5: "oklch(78% 0.14 85)",
    cat_6: "oklch(64% 0.14 150)",
    cat_7: "oklch(66% 0.1 195)",
    cat_8: "oklch(62% 0.02 264)",
    syn_keyword: "oklch(48% 0.19 285)",
    syn_string: "oklch(50% 0.12 170)",
    syn_number: "oklch(55% 0.15 70)",
    syn_comment: "oklch(60% 0.008 264)",
    syn_doc: "oklch(52% 0.06 170)",
    syn_function: "oklch(47% 0.15 240)",
    syn_type: "oklch(52% 0.17 350)",
    syn_constant: "oklch(55% 0.15 45)",
    syn_field: "oklch(45% 0.05 264)",
    syn_annotation: "oklch(52% 0.12 120)",
    syn_operator: "oklch(38% 0.01 264)",
    syn_tag: "oklch(50% 0.16 20)",
    ai_1: "oklch(60% 0.2 275)",
    ai_2: "oklch(63% 0.22 305)",
    ai_3: "oklch(77% 0.15 60)",
    ai_text_1: "oklch(50% 0.2 275)",
    ai_text_2: "oklch(50% 0.22 305)",
    ai_text_3: "oklch(50% 0.14 60)",
    vcs_added: "oklch(64% 0.15 150)",
    vcs_modified: "oklch(64% 0.14 250)",
    vcs_deleted: "oklch(60% 0.02 264)",
    vcs_conflict: "oklch(61% 0.2 25)",
    tooltip: "oklch(22% 0.006 264)",
    tooltip_fg: "oklch(97% 0 0)",
    caret_row: "oklch(23% 0.01 264 / 0.035)",
    selection_text: "oklch(62% 0.16 256 / 0.22)",
    scrim: "oklch(15% 0.01 264 / 0.36)",
};

/// Dark theme colours.
pub const DARK: Palette<&str> = Palette {
    canvas: "oklch(15.5% 0.003 264)",
    panel: "oklch(19.8% 0.0035 264)",
    surface: "oklch(23% 0.004 264)",
    raised: "oklch(26.2% 0.0045 264)",
    overlay: "oklch(29.4% 0.005 264)",
    dialog: "oklch(32.6% 0.0055 264)",
    inset: "oklch(17.2% 0.0035 264)",
    field: "oklch(26.5% 0.004 264)",
    fg: "oklch(95% 0.002 264)",
    fg_muted: "oklch(80% 0.005 264)",
    fg_subtle: "oklch(70% 0.006 264)",
    fg_disabled: "oklch(46% 0.005 264)",
    fg_on_accent: "oklch(99% 0 0)",
    ink: "oklch(95% 0.002 264)",
    on_ink: "oklch(18% 0.004 264)",
    on_fill: "oklch(18% 0.004 264)",
    line: "oklch(34% 0.006 264)",
    line_strong: "oklch(40% 0.007 264)",
    line_soft: "oklch(29% 0.005 264)",
    hover: "oklch(100% 0 0 / 0.05)",
    hover_2: "oklch(100% 0 0 / 0.08)",
    pressed: "oklch(100% 0 0 / 0.11)",
    selected: "oklch(100% 0 0 / 0.12)",
    selected_inactive: "oklch(100% 0 0 / 0.05)",
    focus_ring: "oklch(70% 0.15 254)",
    key_top: "oklch(95% 0.002 264 / 0.11)",
    key_bot: "oklch(95% 0.002 264 / 0.08)",
    key_ring: "oklch(95% 0.002 264 / 0.09)",
    key_down: "oklch(16.5% 0.003 264)",
    tray_top: "oklch(24% 0.004 264)",
    tray_bot: "oklch(21% 0.0035 264)",
    well: "oklch(14.5% 0.003 264)",
    live: "oklch(75% 0.17 150)",
    accent: "oklch(66% 0.17 254)",
    accent_hover: "oklch(71% 0.16 254)",
    accent_solid: "oklch(51% 0.19 254)",
    accent_tint: "oklch(66% 0.17 254 / 0.16)",
    accent_fg: "oklch(80% 0.11 254)",
    success: "oklch(71% 0.15 152)",
    success_tint: "oklch(71% 0.15 152 / 0.14)",
    success_fg: "oklch(82% 0.12 152)",
    warning: "oklch(80% 0.14 80)",
    warning_tint: "oklch(80% 0.14 80 / 0.14)",
    warning_fg: "oklch(86% 0.11 85)",
    danger: "oklch(68% 0.18 25)",
    danger_solid: "oklch(52% 0.2 25)",
    danger_tint: "oklch(68% 0.18 25 / 0.15)",
    danger_fg: "oklch(82% 0.11 25)",
    info: "oklch(72% 0.11 230)",
    info_tint: "oklch(72% 0.11 230 / 0.14)",
    info_fg: "oklch(84% 0.08 230)",
    cat_1: "oklch(70% 0.14 256)",
    cat_2: "oklch(70% 0.16 295)",
    cat_3: "oklch(74% 0.16 350)",
    cat_4: "oklch(76% 0.14 50)",
    cat_5: "oklch(83% 0.12 85)",
    cat_6: "oklch(73% 0.13 150)",
    cat_7: "oklch(75% 0.09 195)",
    cat_8: "oklch(68% 0.02 264)",
    syn_keyword: "oklch(76% 0.12 285)",
    syn_string: "oklch(78% 0.1 170)",
    syn_number: "oklch(80% 0.12 80)",
    syn_comment: "oklch(58% 0.008 264)",
    syn_doc: "oklch(66% 0.06 170)",
    syn_function: "oklch(80% 0.1 230)",
    syn_type: "oklch(78% 0.11 350)",
    syn_constant: "oklch(78% 0.12 50)",
    syn_field: "oklch(80% 0.05 264)",
    syn_annotation: "oklch(78% 0.1 115)",
    syn_operator: "oklch(82% 0.01 264)",
    syn_tag: "oklch(78% 0.11 20)",
    ai_1: "oklch(69% 0.17 275)",
    ai_2: "oklch(71% 0.19 305)",
    ai_3: "oklch(82% 0.13 65)",
    ai_text_1: "oklch(69% 0.17 275)",
    ai_text_2: "oklch(71% 0.19 305)",
    ai_text_3: "oklch(82% 0.13 65)",
    vcs_added: "oklch(72% 0.14 150)",
    vcs_modified: "oklch(70% 0.13 250)",
    vcs_deleted: "oklch(55% 0.02 264)",
    vcs_conflict: "oklch(70% 0.18 25)",
    tooltip: "oklch(30% 0.005 264)",
    tooltip_fg: "oklch(97% 0 0)",
    caret_row: "oklch(100% 0 0 / 0.035)",
    selection_text: "oklch(66% 0.16 256 / 0.3)",
    scrim: "oklch(5% 0 0 / 0.55)",
};

/// Corner radii in px. HorizonUI 1.1 uses four tiers plus pills (`height / 2`, for keys, buttons and toolbars):
/// sm 6 (`chip`), md 8 (`control`, `field`, `key`: controls and rows), lg 12 (`card`), xl 16 (`tray`, `window`).
/// Nested surfaces are concentric: inner radius = outer radius − padding (a tray of 16 with 8 padding holds rows of
/// 8). 1.0 (web) used 6, 9, 10, 12, 14, 20, 20.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius {
    pub chip: f32,
    pub control: f32,
    pub field: f32,
    pub key: f32,
    pub card: f32,
    pub tray: f32,
    pub window: f32,
}

pub const RADIUS: Radius = Radius { chip: 6., control: 8., field: 8., key: 8., card: 12., tray: 16., window: 16. };

/// One step of the type scale: font size and line height in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStep {
    pub size: f32,
    pub line_height: f32,
}

const fn step(size: f32, line_height: f32) -> TextStep {
    TextStep { size, line_height }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextScale {
    pub xs: TextStep,
    pub sm: TextStep,
    pub base: TextStep,
    pub md: TextStep,
    pub lg: TextStep,
    pub xl: TextStep,
    /// `2xl` in the source.
    pub xxl: TextStep,
}

pub const TEXT: TextScale = TextScale {
    xs: step(11., 14.),
    sm: step(12., 16.),
    base: step(13., 18.),
    md: step(14., 20.),
    lg: step(16., 22.),
    xl: step(20., 26.),
    xxl: step(26., 32.),
};

/// Control and row heights in px for one density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub control_sm: f32,
    pub control_md: f32,
    pub control_lg: f32,
    pub field: f32,
    pub field_lg: f32,
    pub key_sm: f32,
    pub key: f32,
    pub row: f32,
    pub list_row: f32,
    pub palette_row: f32,
}

pub const SPACING_COMFORTABLE: Spacing = Spacing {
    control_sm: 26., control_md: 30., control_lg: 36., field: 34., field_lg: 40.,
    key_sm: 30., key: 40., row: 26., list_row: 36., palette_row: 40.,
};

pub const SPACING_COMPACT: Spacing = Spacing {
    control_sm: 24., control_md: 26., control_lg: 32., field: 30., field_lg: 36.,
    key_sm: 26., key: 34., row: 22., list_row: 30., palette_row: 34.,
};

/// Preferred font families. GPUI resolves one family name through the OS font system (no CSS fallback stack), so
/// [`crate::theme::Theme::new`] swaps in the fallback when the preferred family is not installed.
pub const FONT_SANS: &str = "Inter";
pub const FONT_SANS_FALLBACK: &str = ".SystemUIFont";
pub const FONT_MONO: &str = "JetBrains Mono";
pub const FONT_MONO_FALLBACK: &str = "Menlo";

/// Motion durations in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Durations {
    pub press: f32,
    pub d1: f32,
    pub d2: f32,
    pub d3: f32,
}

pub const DURATION: Durations = Durations { press: 0.09, d1: 0.12, d2: 0.18, d3: 0.26 };

/// Padding inside a menu or list tray (web `inset`). `radius.tray = radius.key + tray_pad` keeps the highlight
/// concentric.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inset {
    pub tray_pad: f32,
}

pub const INSET: Inset = Inset { tray_pad: 8. };

// UI scale tables (web `scale.small` / `scale.large`, after macOS control sizes). Regular is the tables above; small
// and large change geometry only (colours, depth and motion are shared). Text steps not listed keep the regular ramp.

/// Small scale: spacing unit ×0.875 (web `unit` 3.5px).
pub const SMALL_UNIT: f32 = 0.875;
/// Large scale: spacing unit ×1.125 (web `unit` 4.5px).
pub const LARGE_UNIT: f32 = 1.125;

pub const RADIUS_SMALL: Radius = Radius { chip: 4., control: 6., field: 6., key: 6., card: 9., tray: 10., window: 10. };
pub const RADIUS_LARGE: Radius = Radius { chip: 7., control: 10., field: 10., key: 10., card: 14., tray: 18., window: 18. };

pub const TEXT_SMALL: TextScale = TextScale { md: step(13., 18.), ..TEXT };
pub const TEXT_LARGE: TextScale =
    TextScale { xs: step(12., 16.), sm: step(13., 18.), base: step(14., 20.), md: step(15., 22.), ..TEXT };

pub const INSET_SMALL: Inset = Inset { tray_pad: 4. };
pub const INSET_LARGE: Inset = Inset { tray_pad: 8. };

pub const SPACING_SMALL_COMFORTABLE: Spacing = Spacing {
    control_sm: 24., control_md: 26., control_lg: 30., field: 28., field_lg: 32.,
    key_sm: 26., key: 32., row: 24., list_row: 28., palette_row: 32.,
};

pub const SPACING_SMALL_COMPACT: Spacing = Spacing {
    control_sm: 24., control_md: 24., control_lg: 28., field: 24., field_lg: 28.,
    key_sm: 24., key: 28., row: 24., list_row: 24., palette_row: 28.,
};

pub const SPACING_LARGE_COMFORTABLE: Spacing = Spacing {
    control_sm: 30., control_md: 34., control_lg: 40., field: 38., field_lg: 44.,
    key_sm: 34., key: 44., row: 30., list_row: 40., palette_row: 44.,
};

pub const SPACING_LARGE_COMPACT: Spacing = Spacing {
    control_sm: 26., control_md: 30., control_lg: 36., field: 34., field_lg: 40.,
    key_sm: 30., key: 40., row: 26., list_row: 34., palette_row: 40.,
};
