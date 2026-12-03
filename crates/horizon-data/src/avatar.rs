//! `Avatar` and `AvatarStack` (web `data/Avatar.tsx`).
//!
//! Avatar: `relative inline-flex shrink-0` at 16/20/24/32/40px; the face is a `rounded-full font-semibold
//! leading-none` circle with the initials on a categorical colour hashed from the name (`on-fill` text), the Bot glyph
//! on the AI gradient for agents, or an image (initials when it fails to load). Presence dot: `absolute bottom-0
//! right-0 rounded-full ring-2 ring-hz-surface` in the status colour.
//!
//! AvatarStack: avatars overlapping by 6px (`-ml-1.5`), each with a 2px `surface` ring, plus a `+N` chip
//! (`bg-hz-hover-2 text-hz-fg-muted`, tabular) when more people than `max`.
//!
//! Rings: a CSS `ring-2` is a 2px spread shadow that grows the circle. GPUI keeps a spread shadow's corner radius at
//! the element's (the ring would turn into a rounded square), so the ring is a `surface` circle 2px larger behind the
//! face. The stack lays its avatars out absolutely at `i * (size - 6)`: negative margins on a last flex child collapse
//! a shrink-wrapped parent in GPUI.

use crate::paint::{ai_fill, cat_for_name, initials};
use crate::text::line;
use gpui::{
    App, FontWeight, Hsla, ImageSource, IntoElement, ObjectFit, ParentElement, RenderOnce, SharedString, Styled,
    StyledImage, Window, div, img, prelude::*, px,
};
use horizon_core::components::text::web_text;
use horizon_core::components::{Icon, IconName};
use horizon_core::{ActiveTheme, Theme};

/// Avatar edge length in px (web `size`: 16 | 20 | 24 | 32 | 40).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AvatarSize {
    S16,
    S20,
    #[default]
    S24,
    S32,
    S40,
}

impl AvatarSize {
    pub const ALL: [AvatarSize; 5] = [Self::S16, Self::S20, Self::S24, Self::S32, Self::S40];

    pub fn px(self) -> f32 {
        match self {
            Self::S16 => 16.,
            Self::S20 => 20.,
            Self::S24 => 24.,
            Self::S32 => 32.,
            Self::S40 => 40.,
        }
    }

    /// Initials font size: `text-[7px]`, `[8px]`, `[10px]`, `hz-xs`, `hz-sm`.
    fn font(self, theme: &Theme) -> f32 {
        match self {
            Self::S16 => 7.,
            Self::S20 => 8.,
            Self::S24 => 10.,
            Self::S32 => theme.text.xs.size,
            Self::S40 => theme.text.sm.size,
        }
    }

    /// Bot glyph size.
    fn glyph(self) -> f32 {
        match self {
            Self::S16 => 9.,
            Self::S20 => 11.,
            Self::S24 => 13.,
            Self::S32 => 17.,
            Self::S40 => 21.,
        }
    }

    /// Presence dot: `size-1.5`, `size-2`, `size-2`, `size-2.5`, `size-2.5`.
    fn dot(self) -> f32 {
        match self {
            Self::S16 => 6.,
            Self::S20 | Self::S24 => 8.,
            Self::S32 | Self::S40 => 10.,
        }
    }
}

/// Presence (web `status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Presence {
    Online,
    Busy,
    Away,
    Offline,
}

impl Presence {
    pub fn color(self, theme: &Theme) -> Hsla {
        let c = &theme.color;
        match self {
            Self::Online => c.success,
            Self::Busy => c.danger,
            Self::Away => c.warning,
            Self::Offline => c.fg_subtle,
        }
    }
}

/// A 2px annulus in `ring` around a `size` px circle at the parent's origin (see the module docs). A border on an
/// absolute, childless element: it takes no layout from the circle and leaves the inside transparent, as CSS's ring
/// does (the translucent `+N` chip shows the avatar it overlaps).
fn ringed(size: f32, ring: Hsla) -> gpui::Div {
    div().absolute().top(px(-2.)).left(px(-2.)).size(px(size + 4.)).rounded_full().border_2().border_color(ring)
}

/// Person or agent avatar.
#[derive(IntoElement)]
pub struct Avatar {
    name: SharedString,
    src: Option<ImageSource>,
    size: AvatarSize,
    presence: Option<Presence>,
    bot: bool,
    ring: bool,
}

impl Avatar {
    /// 24px, initials of `name` on its hashed categorical colour.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Avatar { name: name.into(), src: None, size: AvatarSize::S24, presence: None, bot: false, ring: false }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Image covering the circle; the initials show when it fails to load.
    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }

    /// Presence dot at the bottom right.
    pub fn presence(mut self, presence: Presence) -> Self {
        self.presence = Some(presence);
        self
    }

    /// Agent avatar: the Bot glyph on the AI gradient.
    pub fn bot(mut self, bot: bool) -> Self {
        self.bot = bot;
        self
    }

    /// 2px `surface` ring around the circle (web `ring-2 ring-hz-surface`, as AvatarStack sets).
    pub fn ring(mut self, ring: bool) -> Self {
        self.ring = ring;
        self
    }
}

impl RenderOnce for Avatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Avatar { name, src, size, presence, bot, ring } = self;
        let edge = size.px();
        let initials: SharedString = initials(&name).into();
        let font = size.font(cx.theme());
        let label = (!bot).then(|| line(initials.clone(), font, None, Some(FontWeight::SEMIBOLD), false, window));
        let cat = cat_for_name(&name).color(cx);
        let theme = cx.theme();
        let c = &theme.color;
        let surface = c.surface;

        let face = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .size_full()
            .rounded_full()
            .text_size(px(font))
            .line_height(px(font))
            .font_weight(FontWeight::SEMIBOLD);
        let face = match (src, bot) {
            (Some(src), _) => {
                let (on_fill, initials) = (c.on_fill, initials.clone());
                let fallback = move || {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(cat)
                        .text_color(on_fill)
                        .child(web_text(initials.clone()))
                        .into_any_element()
                };
                face.child(img(src).size_full().rounded_full().object_fit(ObjectFit::Cover).with_fallback(fallback))
            }
            (None, true) => face
                .text_color(c.on_fill)
                .children(ai_fill(theme).map(|layer| layer.rounded_full()))
                .child(Icon::new(IconName::Bot).size(px(size.glyph()))),
            (None, false) => face.bg(cat).text_color(c.on_fill).children(label),
        };

        let dot = presence.map(|presence| {
            let d = size.dot();
            div()
                .absolute()
                .right_0()
                .bottom_0()
                .size(px(d))
                .child(ringed(d, surface))
                .child(div().absolute().inset_0().rounded_full().bg(presence.color(theme)))
        });

        div()
            .relative()
            .flex_none()
            .size(px(edge))
            .when(ring, |this| this.child(ringed(edge, surface)))
            .child(face)
            .children(dot)
    }
}

/// One person in an [`AvatarStack`].
#[derive(Clone)]
pub struct Person {
    pub name: SharedString,
    pub src: Option<ImageSource>,
}

impl Person {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Person { name: name.into(), src: None }
    }

    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }
}

impl<S: Into<SharedString>> From<S> for Person {
    fn from(name: S) -> Self {
        Person::new(name)
    }
}

/// Overlapping avatars with a `+N` overflow chip.
#[derive(IntoElement)]
pub struct AvatarStack {
    people: Vec<Person>,
    max: usize,
    size: AvatarSize,
}

impl AvatarStack {
    /// Shows up to 3 people at 24px (the web defaults).
    pub fn new(people: impl IntoIterator<Item = impl Into<Person>>) -> Self {
        AvatarStack { people: people.into_iter().map(Into::into).collect(), max: 3, size: AvatarSize::S24 }
    }

    /// How many avatars show before the `+N` chip.
    pub fn max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// People beyond `max`.
    pub fn extra(&self) -> usize {
        self.people.len().saturating_sub(self.max)
    }
}

/// Web `-ml-1.5`.
const OVERLAP: f32 = 6.;

impl RenderOnce for AvatarStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let extra = self.extra();
        let size = self.size;
        let edge = size.px();
        let shown = self.people.len().min(self.max);
        let count = shown + usize::from(extra > 0);
        let font = size.font(cx.theme());
        let chip_label =
            (extra > 0).then(|| line(format!("+{extra}").into(), font, None, Some(FontWeight::SEMIBOLD), true, window));
        let theme = cx.theme();
        let c = &theme.color;
        let step = edge - OVERLAP;
        let at = |i: usize| div().absolute().top_0().left(px(i as f32 * step)).size(px(edge));

        let avatars = self.people.into_iter().take(shown).enumerate().map(|(i, person)| {
            let mut avatar = Avatar::new(person.name).size(size).ring(true);
            if let Some(src) = person.src {
                avatar = avatar.src(src);
            }
            at(i).child(avatar)
        });
        let chip = chip_label.map(|label| {
            at(shown).child(ringed(edge, c.surface)).child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(c.hover_2)
                    .text_color(c.fg_muted)
                    .text_size(px(font))
                    .line_height(px(font))
                    .child(label),
            )
        });
        let width = if count == 0 { 0. } else { edge + (count - 1) as f32 * step };
        div().relative().flex_none().w(px(width)).h(px(edge)).children(avatars).children(chip)
    }
}
