//! [`Tone`]: one status-colour vocabulary for every toned component (web `lib/tone.ts`, GPUIX `theme/tone.ts`).
//! Each tone resolves to concrete theme colours once per render: [`Tone::colors`].

use crate::components::icon::IconName;
use crate::theme::Theme;
use gpui::Hsla;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
    Info,
    /// Reserved for AI-related UI. Body text stays ink; the AI hue goes on icons and dots.
    Ai,
}

/// A tone's colours in the active theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneColors {
    /// Soft tinted surface (Badge soft, Banner, InlineAlert, Counter neutral): web `TONE_TINT` background.
    pub tint: Hsla,
    /// Text on the tint: web `TONE_TINT` text.
    pub tint_fg: Hsla,
    /// Foreground on a plain surface (icons, deltas, outline labels): web `TONE_FG`.
    pub fg: Hsla,
    /// The saturated hue itself (glyphs, strokes, pulse rings): web `TONE_TEXT`.
    pub hue: Hsla,
    /// Solid fill; neutral is `ink`: web `TONE_FILL`.
    pub fill: Hsla,
    /// Text on the solid fill: web `FILL_TEXT`.
    pub fill_fg: Hsla,
    /// Hairline ring around a tinted callout: web `TONE_RING`.
    pub ring: Hsla,
    /// Outline badge border: web Badge `OUTLINE_BORDER`.
    pub border: Hsla,
}

impl Tone {
    pub const ALL: [Tone; 7] =
        [Tone::Neutral, Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger, Tone::Info, Tone::Ai];

    pub fn colors(self, theme: &Theme) -> ToneColors {
        let c = &theme.color;
        let hued = |hue: Hsla, tint: Hsla, fg: Hsla| ToneColors {
            tint,
            tint_fg: fg,
            fg,
            hue,
            fill: hue,
            fill_fg: c.on_fill,
            ring: hue.opacity(0.25),
            border: hue,
        };
        match self {
            Tone::Neutral => ToneColors {
                tint: c.hover_2,
                tint_fg: c.fg_muted,
                fg: c.fg_muted,
                hue: c.fg_subtle,
                fill: c.ink,
                fill_fg: c.on_ink,
                ring: c.line,
                border: c.line_strong,
            },
            Tone::Accent => hued(c.accent, c.accent_tint, c.accent_fg),
            Tone::Success => hued(c.success, c.success_tint, c.success_fg),
            Tone::Warning => hued(c.warning, c.warning_tint, c.warning_fg),
            Tone::Danger => hued(c.danger, c.danger_tint, c.danger_fg),
            Tone::Info => hued(c.info, c.info_tint, c.info_fg),
            Tone::Ai => ToneColors {
                tint: c.ai_2.opacity(0.1),
                tint_fg: c.fg,
                fg: c.fg,
                hue: c.ai_2,
                fill: c.ai_2,
                fill_fg: c.on_fill,
                ring: c.ai_2.opacity(0.25),
                border: c.ai_2,
            },
        }
    }

    /// The default glyph for the tone (web `toneIcon`).
    pub fn icon(self) -> IconName {
        match self {
            Tone::Success => IconName::Success,
            Tone::Warning => IconName::Warning,
            Tone::Danger => IconName::Error,
            Tone::Ai => IconName::Sparkles,
            Tone::Neutral | Tone::Accent | Tone::Info => IconName::Info,
        }
    }
}
