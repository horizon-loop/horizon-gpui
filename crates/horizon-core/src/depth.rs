//! The tactile layer (keycaps, trays, wells, ink fills, card elevations) as data. Port of
//! `horizon-ui-gpuix/src/theme/depth.ts`; the recipes are identical, the values resolved to GPUI colours.
//!
//! The CSS source stacks up to five box-shadows per surface (ring, drop, inset highlight, inset shade). Each look is
//! decomposed into:
//!
//! ```text
//!   ring    1px ring outside the box (CSS `0 0 0 1px`)
//!   edges   the lit top edge and the bottom edge, 1px bands (CSS inset lines; on opaque faces composited onto the face)
//!   face    solid, vertical gradient, or the split AI gradient
//!   inset   sunken looks: a shade at the top fading into the face over `size` px
//!   tight   the tight drop  ┐ GPUI takes a list of shadows per element, so both drops can sit on one element
//!   shadow  the wide drop   ┘ (GPUIX could paint only one and needed an extra layer for `tight`).
//! ```
//!
//! Rendering these is [`crate::surface`]'s job.

use crate::color::{BLACK, Oklch, WHITE, alpha, mix, parse};
use crate::tokens::Palette;
use crate::theme::ThemeName;
use gpui::{Background, BoxShadow, ColorSpace, Hsla, linear_color_stop, linear_gradient, point, px};

/// A surface's paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Solid(Hsla),
    /// Top to bottom; the bottom colour is reached at `end` (0..1) and held from there.
    Vertical { top: Hsla, bottom: Hsla, end: f32 },
    /// Left to right with a middle stop at `split` (0..1). GPUI gradients carry two stops, so this paints as two
    /// halves, each an Oklab gradient (the AI fill).
    Split { split: f32, left: (Hsla, Hsla), right: (Hsla, Hsla) },
}

impl Paint {
    pub fn vertical(top: Hsla, bottom: Hsla) -> Self {
        Paint::Vertical { top, bottom, end: 1. }
    }

    /// The single GPUI background for solid and vertical paints. `Split` needs two elements: see
    /// [`Paint::split_halves`].
    pub fn background(&self) -> Option<Background> {
        match *self {
            Paint::Solid(color) => Some(color.into()),
            Paint::Vertical { top, bottom, end } => {
                Some(linear_gradient(180., linear_color_stop(top, 0.), linear_color_stop(bottom, end)))
            }
            Paint::Split { .. } => None,
        }
    }

    /// `(split, left, right)` backgrounds for a split paint.
    pub fn split_halves(&self) -> Option<(f32, Background, Background)> {
        match *self {
            Paint::Split { split, left, right } => {
                let half = |(from, to): (Hsla, Hsla)| {
                    linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.))
                        .color_space(ColorSpace::Oklab)
                };
                Some((split, half(left), half(right)))
            }
            _ => None,
        }
    }
}

/// Sunken surfaces: a shade at the top edge fading into a solid face over `size` px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inset {
    pub color: Hsla,
    pub size: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Depth {
    pub ring: Hsla,
    /// The ring sits inside the edge (CSS `inset 0 0 0 1px`: sunken `key-down` and `well`) instead of outside it.
    pub ring_inset: bool,
    pub edge_top: Hsla,
    pub edge_bottom: Hsla,
    pub face: Paint,
    pub inset: Option<Inset>,
    /// The wide (outer) drop.
    pub shadow: Option<BoxShadow>,
    /// The tight drop under the wide one.
    pub tight: Option<BoxShadow>,
}

impl Depth {
    /// Whether the face lets the backdrop through (the dark keycap's fg tints, web `key-top` / `key-bot` at 11% / 8%):
    /// the face then composites over whatever surface is under it, as in CSS.
    pub fn translucent(&self) -> bool {
        match self.face {
            Paint::Solid(color) => color.a < 1.,
            Paint::Vertical { top, bottom, .. } => top.a < 1. || bottom.a < 1.,
            Paint::Split { .. } => false,
        }
    }

    /// Everything this recipe paints as GPUI box shadows on the surface's own element, bottom to top: the wide drop,
    /// the tight drop, the ring (CSS `0 0 0 1px`: a 1px spread shadow, outside the box, taking no layout), then the
    /// lit top edge and the bottom edge as 1px inset shadows (CSS `inset 0 1px 0` / `inset 0 -1px 0`; the band
    /// follows the corner curve). An edge is skipped when it equals the face colour it would sit on. Drop shadows
    /// paint under the background (GPUI does not clip a drop shadow to outside the box), so they need an opaque face.
    ///
    /// A [translucent](Depth::translucent) face would show the drops and the spread ring through it (the ring twice:
    /// once under the face, once outside it), so for those only the inset shadows are listed; [`crate::surface`] paints
    /// the ring and the drops as layers outside the box ([`Depth::outer_drops`]). Their edges are washes over the face
    /// (CSS inset shadows paint over the background), so they may be translucent too.
    ///
    /// One deviation from CSS: a GPUI spread shadow keeps the element's corner radius instead of growing it by the
    /// spread, so the ring is √2 px instead of 1px thick on each corner's diagonal.
    ///
    /// Split faces paint their edges with layers instead (see [`crate::surface`]): their halves are children and
    /// would cover inset shadows.
    pub fn box_shadows(&self) -> Vec<BoxShadow> {
        let (face_top, face_bottom) = match self.face {
            Paint::Solid(color) => (Some(color), Some(color)),
            Paint::Vertical { top, bottom, .. } => (Some(top), Some(bottom)),
            Paint::Split { .. } => (None, None),
        };
        let face_top = match self.inset {
            Some(inset) => Some(inset.color),
            None => face_top,
        };
        let edge = |color: Hsla, face: Option<Hsla>, offset_y: f32| {
            (face.is_some_and(|face| face != color)).then(|| BoxShadow {
                color,
                offset: point(px(0.), px(offset_y)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: true,
            })
        };
        let ring = Some(self.ring_shadow());
        let (outer_ring, inner_ring) = if self.ring_inset { (None, ring) } else { (ring, None) };
        let translucent = self.translucent();
        [
            self.shadow.clone(),
            self.tight.clone(),
            outer_ring,
            edge(self.edge_top, face_top, 1.),
            edge(self.edge_bottom, face_bottom, -1.),
            inner_ring,
        ]
        .into_iter()
        .flatten()
        .filter(|shadow| shadow.inset || !translucent)
        .collect()
    }

    /// The drops outside the box (wide, then tight), for a translucent face's drop layer.
    pub fn outer_drops(&self) -> Vec<BoxShadow> {
        [self.shadow.clone(), self.tight.clone()].into_iter().flatten().filter(|shadow| !shadow.inset).collect()
    }

    /// The ring as a 1px spread shadow (see [`Depth::box_shadows`]), outside the box or, for `ring_inset`, inside
    /// it (GPUI shrinks an inset shadow's hole and its corner radii by the spread, as CSS does).
    pub fn ring_shadow(&self) -> BoxShadow {
        BoxShadow {
            color: self.ring,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: self.ring_inset,
        }
    }

    /// No surface at all (ghost toolbar keys at rest): transparent face, ring and edges, no drops. A
    /// [`crate::Surface`] painting it adds nothing but its hover and press washes.
    pub fn ghost() -> Depth {
        let clear = gpui::transparent_black();
        Depth {
            ring: clear,
            ring_inset: false,
            edge_top: clear,
            edge_bottom: clear,
            face: Paint::Solid(clear),
            inset: None,
            shadow: None,
            tight: None,
        }
    }
}

/// Shadow levels 0..=4: 0 is the hairline-ring card, 1..4 are DOM `shadow-hz-1..4`.
pub type ElevationLevel = usize;

/// Every depth recipe for one theme.
#[derive(Clone, Debug)]
pub struct DepthSet {
    /// Raised keycap at rest (hover tints it), sunk when pressed.
    pub key: Depth,
    pub key_down: Depth,
    /// A highlighted or selected row, tab or option (menus, selects, command palette, model picker, pagination, editor
    /// and dock tabs, gliding list highlights): HorizonUI 1.1 raises it, the `key` recipe, as the selected toolbar key
    /// and the SegmentedControl thumb. 1.0 sank it (`key_down`), which read as a hole in dark trays.
    pub highlight: Depth,
    /// Raised container for toolbars, palettes, action bars.
    pub tray: Depth,
    /// Sunken field, search well, segmented track.
    pub well: Depth,
    /// Ink (primary), accent and danger fills, and the AI gradient.
    pub ink: Depth,
    pub accent: Depth,
    pub danger: Depth,
    pub ai: Depth,
    /// Separator line (vertical and horizontal dividers). 1.0 engraved a dark and a highlight line; 1.1 draws one.
    pub groove: Hsla,
    /// DOM `shadow-hz-1..4` on its level's fill (`elevation[0]` is the hairline-ring card): a ring outside the box,
    /// the dark theme's lit top edge, a tight drop and a wide drop.
    pub elevation: [Depth; 5],
    light: bool,
    line: Oklch,
}

fn drop(offset_y: f32, blur: f32, color: Oklch) -> BoxShadow {
    BoxShadow {
        color: color.to_hsla(),
        offset: point(px(0.), px(offset_y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    }
}

fn vertical(top: Oklch, bottom: Oklch) -> Paint {
    Paint::vertical(top.to_hsla(), bottom.to_hsla())
}

/// The source's shadow colour in light themes (`ink`).
fn ink_shade() -> Oklch {
    parse("oklch(23% 0.01 264)").expect("static token")
}

/// DOM tokens.ts `shadow.light/dark "1".."4"`: ring alpha, inset top highlight alpha (dark), tight and wide drops
/// as `(y, blur, alpha)`.
struct Level {
    ring: f32,
    hi: f32,
    tight: (f32, f32, f32),
    wide: (f32, f32, f32),
}

const LEVELS_LIGHT: [Level; 4] = [
    Level { ring: 0.055, hi: 0., tight: (1., 2., 0.04), wide: (2., 6., 0.03) },
    Level { ring: 0.055, hi: 0., tight: (2., 4., 0.04), wide: (8., 20., 0.06) },
    Level { ring: 0.06, hi: 0., tight: (6., 12., 0.05), wide: (18., 40., 0.1) },
    Level { ring: 0.06, hi: 0., tight: (10., 20., 0.06), wide: (32., 80., 0.16) },
];

const LEVELS_DARK: [Level; 4] = [
    Level { ring: 0.07, hi: 0.03, tight: (1., 2., 0.45), wide: (2., 6., 0.25) },
    Level { ring: 0.09, hi: 0.05, tight: (2., 4., 0.4), wide: (8., 24., 0.45) },
    Level { ring: 0.1, hi: 0.07, tight: (4., 10., 0.45), wide: (18., 44., 0.55) },
    Level { ring: 0.12, hi: 0.09, tight: (10., 24., 0.5), wide: (36., 90., 0.7) },
];

fn elevation_recipe(light: bool, line: Oklch, level: ElevationLevel, face: Oklch) -> Depth {
    assert!(level <= 4, "elevation level {level} out of range 0..=4");
    let solid = face.to_hsla();
    if level == 0 {
        return Depth {
            ring: line.to_hsla(),
            ring_inset: false,
            edge_top: solid,
            edge_bottom: solid,
            face: Paint::Solid(solid),
            inset: None,
            shadow: None,
            tight: None,
        };
    }
    let shade = if light { ink_shade() } else { BLACK };
    let l = &(if light { &LEVELS_LIGHT } else { &LEVELS_DARK })[level - 1];
    Depth {
        ring: alpha(if light { ink_shade() } else { WHITE }, l.ring).to_hsla(),
        ring_inset: false,
        edge_top: if l.hi > 0. { mix(face, WHITE, l.hi).to_hsla() } else { solid },
        edge_bottom: solid,
        face: Paint::Solid(solid),
        inset: None,
        tight: Some(drop(l.tight.0, l.tight.1, alpha(shade, l.tight.2))),
        shadow: Some(drop(l.wide.0, l.wide.1, alpha(shade, l.wide.2))),
    }
}

impl DepthSet {
    pub fn new(name: ThemeName, c: &Palette<Oklch>) -> Self {
        let light = name == ThemeName::Light;
        let shade = if light { ink_shade() } else { BLACK };
        let h = Oklch::to_hsla;

        // `shadow-hz-fill`, 1.1: ring black 22% / 35%, lit top edge white 6% / 10% over the face (1.0: 12% / 20%), drop
        // `0 1px 2px` ink 12% / black 25%. No bottom edge.
        let fill_edges = |top: Oklch, bottom: Oklch, face: Paint| Depth {
            ring: h(alpha(BLACK, if light { 0.22 } else { 0.35 })),
            ring_inset: false,
            edge_top: h(mix(top, WHITE, if light { 0.06 } else { 0.1 })),
            edge_bottom: h(bottom),
            face,
            inset: None,
            shadow: Some(drop(1., 2., alpha(shade, if light { 0.12 } else { 0.25 }))),
            tight: None,
        };

        // 1.1 halves the fills' gradient (1.0 lifted the top 8% toward white).
        let ink_top = if light { mix(c.ink, WHITE, 0.05) } else { parse("oklch(97% 0 0)").expect("static token") };
        let ink_bot = if light { c.ink } else { parse("oklch(92% 0.002 264)").expect("static token") };
        let accent_top = mix(c.accent_solid, WHITE, 0.05);

        let fills = [c.surface, c.surface, c.raised, c.overlay, c.dialog];
        let elevation = std::array::from_fn(|level| elevation_recipe(light, c.line, level, fills[level]));

        // `shadow-hz-key`: ring, one drop (`0 1px 1.5px` ink 5% / `0 1px 2px` black 25%), lit top edge (white over the
        // white light face: invisible; white 5% over the dark face). No bottom edge. The dark face is a translucent fg
        // tint, so it is always a step lighter than the surface under it (see `Depth::translucent`).
        let key = Depth {
            ring: h(c.key_ring),
            ring_inset: false,
            edge_top: h(if light { WHITE } else { alpha(WHITE, 0.05) }),
            edge_bottom: h(c.key_bot),
            face: vertical(c.key_top, c.key_bot),
            inset: None,
            shadow: Some(drop(1., if light { 1.5 } else { 2. }, alpha(shade, if light { 0.05 } else { 0.25 }))),
            tight: None,
        };

        Self {
            highlight: key.clone(),
            key,
            // Sunken key: presses of standalone keycaps and secondary buttons. 1.1 softens the dark shade so it no
            // longer reads darker than the canvas: ring 50% → 35%, top edge 60% → 40%, inset 45% → 28% over 3px.
            key_down: Depth {
                ring: h(alpha(shade, if light { 0.07 } else { 0.35 })),
                ring_inset: true,
                edge_top: h(mix(c.key_down, shade, if light { 0.12 } else { 0.4 })),
                edge_bottom: h(c.key_down),
                face: Paint::Solid(h(c.key_down)),
                inset: Some(Inset {
                    color: h(mix(c.key_down, shade, if light { 0.09 } else { 0.28 })),
                    size: 3.,
                }),
                shadow: None,
                tight: None,
            },
            // 1.1: the dark drop shrinks from `0 16px 40px` 45% to `0 10px 28px` 35%, the ring from 70% to 55%.
            tray: Depth {
                ring: h(alpha(shade, if light { 0.06 } else { 0.55 })),
                ring_inset: false,
                edge_top: h(if light { WHITE } else { mix(c.tray_top, WHITE, 0.07) }),
                edge_bottom: h(c.tray_bot),
                face: vertical(c.tray_top, c.tray_bot),
                inset: None,
                shadow: Some(if light {
                    drop(8., 24., alpha(shade, 0.07))
                } else {
                    drop(10., 28., alpha(shade, 0.35))
                }),
                tight: None,
            },
            well: Depth {
                ring: h(alpha(shade, if light { 0.05 } else { 0.4 })),
                ring_inset: true,
                edge_top: h(mix(c.well, shade, if light { 0.1 } else { 0.45 })),
                edge_bottom: h(c.well),
                face: Paint::Solid(h(c.well)),
                inset: Some(Inset {
                    color: h(mix(c.well, shade, if light { 0.07 } else { 0.3 })),
                    size: 3.,
                }),
                shadow: if light { None } else { Some(drop(1., 0., alpha(WHITE, 0.05))) },
                tight: None,
            },
            ink: fill_edges(ink_top, ink_bot, vertical(ink_top, ink_bot)),
            accent: fill_edges(accent_top, c.accent_solid, vertical(accent_top, c.accent_solid)),
            danger: fill_edges(c.danger_solid, c.danger_solid, Paint::Solid(h(c.danger_solid))),
            // 1.1 drops the AI glow: the gradient carries it.
            ai: Depth {
                ring: h(alpha(c.ai_2, if light { 0.35 } else { 0.45 })),
                ring_inset: false,
                edge_top: h(c.ai_2),
                edge_bottom: h(c.ai_2),
                face: Paint::Split { split: 0.55, left: (h(c.ai_1), h(c.ai_2)), right: (h(c.ai_2), h(c.ai_3)) },
                inset: None,
                shadow: None,
                tight: None,
            },
            groove: h(alpha(shade, if light { 0.12 } else { 0.5 })),
            elevation,
            light,
            line: c.line,
        }
    }

    /// The elevation recipe on another fill (`bg-hz-panel shadow-hz-1`): the lit top edge is recomputed for it.
    pub fn elevation_on(&self, level: ElevationLevel, fill: Oklch) -> Depth {
        elevation_recipe(self.light, self.line, level, fill)
    }

    /// Live dot halo.
    pub fn live_glow(&self, color: Oklch) -> BoxShadow {
        BoxShadow {
            color: alpha(color, 0.45).to_hsla(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(8.),
            spread_radius: px(2.),
            inset: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::theme::{Theme, ThemeName, ThemeOptions};

    #[test]
    fn elevation_shadows_match_css_stack() {
        // Light shadow-hz-1: ring + tight + wide, no inset edges (the light face has no lit edge).
        let light = Theme::new(ThemeOptions::new(ThemeName::Light));
        let shadows = light.depth.elevation[1].box_shadows();
        assert_eq!(shadows.len(), 3);
        assert!(shadows.iter().all(|s| !s.inset));
        assert_eq!(f32::from(shadows[2].spread_radius), 1.);

        // Dark shadow-hz-1 adds the lit top edge as a 1px inset shadow; elevation 0 is the ring only.
        let dark = Theme::new(ThemeOptions::new(ThemeName::Dark));
        let shadows = dark.depth.elevation[1].box_shadows();
        assert_eq!(shadows.len(), 4);
        assert!(shadows[3].inset && f32::from(shadows[3].offset.y) == 1.);
        assert_eq!(dark.depth.elevation[0].box_shadows().len(), 1);
    }

    #[test]
    fn edges_equal_to_the_face_are_skipped() {
        // The well: its top edge is darker than the inset shade it sits on (painted), its bottom edge is the well
        // colour itself (skipped). Its ring is the last inset shadow (CSS `inset 0 0 0 1px`).
        let light = Theme::new(ThemeOptions::new(ThemeName::Light));
        let insets: Vec<_> = light.depth.well.box_shadows().into_iter().filter(|s| s.inset).collect();
        assert_eq!(insets.len(), 2);
        assert_eq!(f32::from(insets[0].offset.y), 1.);
        assert_eq!(f32::from(insets[1].spread_radius), 1.);
    }

    #[test]
    fn key_matches_css_stack() {
        // Light shadow-hz-key: `0 0 0 1px key-ring, 0 1px 1.5px ink/5%, inset 0 1px 0 white`; the white edge sits on
        // the white face top, so only the drop and the ring paint.
        let light = Theme::new(ThemeOptions::new(ThemeName::Light));
        assert!(!light.depth.key.translucent());
        let shadows = light.depth.key.box_shadows();
        assert_eq!(shadows.len(), 2);
        assert_eq!((f32::from(shadows[0].offset.y), f32::from(shadows[0].blur_radius)), (1., 1.5));
        assert_eq!(f32::from(shadows[1].spread_radius), 1.);

        // Dark: a translucent fg tint, so the drop and ring paint outside the box (Surface layers) and the element
        // keeps only the lit top edge (white 5%).
        let dark = Theme::new(ThemeOptions::new(ThemeName::Dark));
        assert!(dark.depth.key.translucent());
        let shadows = dark.depth.key.box_shadows();
        assert_eq!(shadows.len(), 1);
        assert!(shadows[0].inset && f32::from(shadows[0].offset.y) == 1.);
        assert!((shadows[0].color.a - 0.05).abs() < 1e-3);
        let drops = dark.depth.key.outer_drops();
        assert_eq!(drops.len(), 1);
        assert_eq!((f32::from(drops[0].offset.y), f32::from(drops[0].blur_radius)), (1., 2.));
    }

    #[test]
    fn fills_share_the_softer_fill_stack() {
        // shadow-hz-fill: ring black 22% / 35%, drop `0 1px 2px`.
        for (name, ring) in [(ThemeName::Light, 0.22), (ThemeName::Dark, 0.35)] {
            let theme = Theme::new(ThemeOptions::new(name));
            for depth in [&theme.depth.ink, &theme.depth.accent, &theme.depth.danger] {
                assert!((depth.ring.a - ring).abs() < 1e-3);
                let drop = depth.shadow.as_ref().expect("fill drop");
                assert_eq!((f32::from(drop.offset.y), f32::from(drop.blur_radius)), (1., 2.));
            }
        }
    }
}
