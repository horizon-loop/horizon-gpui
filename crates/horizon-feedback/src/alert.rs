//! `Banner` (full-width status strip, web `feedback/Banner.tsx`) and `InlineAlert` (tinted callout inside content,
//! web `feedback/InlineAlert.tsx`). Both paint the tone's soft tint (`TONE_TINT`) with the tone glyph; the `ai` tone
//! colours only its glyph.

use horizon_core::sp;
use crate::easing;
use gpui::{
    Animation, AnimationExt, AnyElement, App, BoxShadow, ClickEvent, ElementId, FontWeight, HighlightStyle,
    InteractiveElement, IntoElement, ParentElement, Pixels, Refineable, RenderOnce, SharedString, StyleRefinement,
    Styled, StyledText, Window, canvas, div, point, prelude::FluentBuilder, px,
};
use horizon_core::components::text::web_text;
use horizon_core::prelude::{ButtonVariant, Icon, IconButton, IconName};
use horizon_core::{ActiveTheme, Size, Tone, motion};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type Dismiss = Rc<dyn Fn(&mut Window, &mut App)>;

/// Web `COLLAPSE_MS`: the strip unmounts this long after a dismiss (its height transition runs `dur-2`).
const COLLAPSE: Duration = Duration::from_millis(200);

/// `title` in semibold, a space, then `body`, as one wrapping paragraph (web: two inline spans).
fn title_and_body(title: Option<SharedString>, body: Option<SharedString>) -> StyledText {
    match (title, body) {
        (Some(title), Some(body)) => {
            let len = title.len();
            let text: SharedString = format!("{title} {body}").into();
            StyledText::new(text).with_highlights([(
                0..len,
                HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() },
            )])
        }
        (Some(title), None) => {
            let len = title.len();
            StyledText::new(title).with_highlights([(
                0..len,
                HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() },
            )])
        }
        (None, Some(body)) => StyledText::new(body),
        (None, None) => StyledText::new(""),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    /// Collapsing since the given generation (the animation id).
    Closing(u32),
    Gone,
}

struct BannerState {
    /// Uncontrolled open value.
    open: bool,
    phase: Phase,
    generation: u32,
    /// The strip's laid-out height, recorded while open: the collapse starts from it.
    height: Rc<Cell<f32>>,
}

/// Full-width status strip with a dismiss button. Dismissing collapses it out of the layout (180 ms), then unmounts
/// it. Open state is controlled ([`Banner::open`] + [`Banner::on_open_change`]) or kept by the banner (keyed by `id`).
#[derive(IntoElement)]
pub struct Banner {
    id: ElementId,
    tone: Tone,
    title: Option<SharedString>,
    body: Option<SharedString>,
    action: Option<AnyElement>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChange>,
    on_dismiss: Option<Dismiss>,
    style: StyleRefinement,
}

impl Banner {
    /// An `info` banner, open by default.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Banner {
            id: id.into(),
            tone: Tone::Info,
            title: None,
            body: None,
            action: None,
            open: None,
            default_open: true,
            on_open_change: None,
            on_dismiss: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Bold lead-in before the body.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The message (web `children`).
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// Controls before the dismiss button (a small button).
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    /// Controlled visibility; pair with [`Banner::on_open_change`].
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(listener));
        self
    }

    /// Called when the user dismisses (before `on_open_change(false)`).
    pub fn on_dismiss(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(listener));
        self
    }
}

impl Styled for Banner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Banner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let default_open = self.default_open;
        let state = window.use_keyed_state((self.id.clone(), "hz-banner"), cx, |_, _| BannerState {
            open: default_open,
            phase: if default_open { Phase::Open } else { Phase::Gone },
            generation: 0,
            height: Rc::new(Cell::new(0.)),
        });
        let open = self.open.unwrap_or(state.read(cx).open);
        let reduced = motion::reduced(cx);
        // Phase transitions: open → closing (timer to gone), gone/closing → open.
        let phase = state.read(cx).phase;
        let phase = match (open, phase) {
            (true, Phase::Open) | (false, Phase::Gone) | (false, Phase::Closing(_)) => phase,
            (true, _) => {
                state.update(cx, |s, _| s.phase = Phase::Open);
                Phase::Open
            }
            (false, Phase::Open) if reduced => {
                state.update(cx, |s, _| s.phase = Phase::Gone);
                Phase::Gone
            }
            (false, Phase::Open) => state.update(cx, |s, cx| {
                s.generation += 1;
                let generation = s.generation;
                s.phase = Phase::Closing(generation);
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(COLLAPSE).await;
                    let _ = this.update(cx, |s, cx| {
                        if s.phase == Phase::Closing(generation) {
                            s.phase = Phase::Gone;
                            cx.notify();
                        }
                    });
                })
                .detach();
                s.phase
            }),
        };
        if phase == Phase::Gone {
            return div().into_any_element();
        }

        let theme = cx.theme();
        let tone = self.tone.colors(theme);
        let base = theme.text.base;
        let icon_color = (self.tone == Tone::Ai).then_some(tone.hue);
        let controlled = self.open.is_some();
        let on_dismiss = self.on_dismiss;
        let on_open_change = self.on_open_change;
        let dismiss_state = state.downgrade();
        let dismiss = IconButton::new((self.id.clone(), "hz-banner-dismiss"), IconName::Close)
            .label("Dismiss")
            .variant(ButtonVariant::Ghost)
            .size(Size::Sm)
            // Web `text-current hover:text-current`: the strip's tone text colour in every state.
            .text_color(tone.tint_fg)
            .on_click(move |_: &ClickEvent, window, cx| {
                if let Some(listener) = &on_dismiss {
                    listener(window, cx);
                }
                if !controlled {
                    let _ = dismiss_state.update(cx, |s, cx| {
                        s.open = false;
                        cx.notify();
                    });
                }
                if let Some(listener) = &on_open_change {
                    listener(false, window, cx);
                }
            });

        let height = state.read(cx).height.clone();
        let mut strip = div()
            .relative()
            .flex()
            .w_full()
            .items_center()
            .gap(sp(12.))
            .px(sp(16.))
            .py(sp(8.))
            .bg(tone.tint)
            .text_color(tone.tint_fg)
            .text_size(px(base.size))
            .line_height(px(base.line_height))
            .child(div().flex().flex_none().child(
                icon_color.map_or(Icon::new(self.tone.icon()), |c| Icon::new(self.tone.icon()).color(c)).size(sp(16.)),
            ))
            .child(div().flex_1().min_w_0().child(web_text(title_and_body(self.title, self.body))))
            .when_some(self.action, |this, action| {
                this.child(div().flex().flex_none().items_center().gap(sp(8.)).child(action))
            })
            .child(div().flex().flex_none().debug_selector(|| "hz-banner-dismiss".into()).child(dismiss));
        strip.style().refine(&self.style);

        match phase {
            Phase::Closing(generation) => {
                let from = height.get();
                div()
                    .w_full()
                    .flex_none()
                    .overflow_hidden()
                    .child(strip)
                    .with_animation(
                        ("hz-banner-collapse", generation),
                        Animation::new(Duration::from_secs_f32(theme.duration.d2)).with_easing(easing::hz_ease_out),
                        move |this, t| this.h(px(from * (1. - t))),
                    )
                    .into_any_element()
            }
            _ => strip
                .child(
                    canvas(move |bounds, _, _| height.set(f32::from(bounds.size.height)), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
                .into_any_element(),
        }
    }
}

/// A tinted callout placed inside content: tone glyph, bold title, body. `rounded-hz-card p-3` with the tone's 1px
/// ring outside the box.
#[derive(IntoElement)]
pub struct InlineAlert {
    tone: Tone,
    title: Option<SharedString>,
    body: Option<SharedString>,
    icon: Option<IconName>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Default for InlineAlert {
    fn default() -> Self {
        Self::new()
    }
}

impl InlineAlert {
    /// A `warning` alert (the web default tone).
    pub fn new() -> Self {
        InlineAlert {
            tone: Tone::Warning,
            title: None,
            body: None,
            icon: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The message (web `children`).
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// Replaces the tone glyph.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl Styled for InlineAlert {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Web `children` as elements (a message with a Retry button, ...), after `body`.
impl ParentElement for InlineAlert {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

/// CSS `ring-N` on an opaque box: an N px spread shadow outside it (takes no layout). GPUI paints a drop shadow's
/// whole quad, under the box too, so a translucent box needs [`ring_layer`] instead.
pub(crate) fn ring(color: gpui::Hsla, width: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: Pixels::from(width),
        inset: false,
    }
}

/// CSS `ring-N` around a translucent box of corner `radius`: an absolute border layer `width` px outside it (no
/// layout, nothing painted under the box).
pub(crate) fn ring_layer(radius: f32, width: f32, color: gpui::Hsla) -> gpui::Div {
    let w = px(-width);
    div().absolute().top(w).left(w).right(w).bottom(w).border(px(width)).border_color(color).rounded(px(radius + width))
}

impl RenderOnce for InlineAlert {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let tone = self.tone.colors(theme);
        let base = theme.text.base;
        let glyph = Icon::new(self.icon.unwrap_or(self.tone.icon())).size(sp(16.));
        let glyph = if self.tone == Tone::Ai { glyph.color(tone.hue) } else { glyph };
        let has_title = self.title.is_some();
        let radius = theme.radius.card;
        let mut root = div()
            .relative()
            .flex()
            .items_start()
            .gap(sp(10.))
            .p(sp(12.))
            .rounded(px(radius))
            .bg(tone.tint)
            .child(ring_layer(radius, 1., tone.ring))
            .text_color(tone.tint_fg)
            .text_size(px(base.size))
            .line_height(px(base.line_height));
        root.style().refine(&self.style);
        root.child(div().flex().flex_none().mt(sp(2.)).child(glyph)).child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .when_some(self.title, |this, title| {
                    this.child(div().font_weight(FontWeight::SEMIBOLD).child(web_text(title)))
                })
                .when_some(self.body, |this, body| {
                    this.child(div().when(has_title, |d| d.mt(sp(2.))).child(web_text(body)))
                })
                // Element children (a wrapping row of text and buttons) take the row's free width: Taffy sizes a
                // shrink-to-fit column around a `flex-wrap` row at its min-content, which would wrap every item.
                .when(!self.children.is_empty(), |this| {
                    this.flex_1().child(div().min_w_0().when(has_title, |d| d.mt(sp(2.))).children(self.children))
                }),
        )
    }
}
