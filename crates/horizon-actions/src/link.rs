//! `Link` (web `actions/Link.tsx`; GPUIX `actions/Link.tsx`): inline text link.
//!
//! Web look: `inline-flex items-center gap-1 rounded-hz-chip underline-offset-2 hover:underline`, `accent-fg`
//! (muted: `fg-muted`, hover `fg`), the inherited text size, a 14px external-link glyph when `external`. Focus ring
//! `hz-focus-ring` on the chip radius. Activation opens `href` with the platform handler (`App::open_url`) unless an
//! `on_click` handles it (in-app navigation). `href` opens only URLs the allowlist in `horizon_core::url` passes
//! (http, https, mailto); any other `href` keeps the link look and does nothing. `href_unchecked` opens any URL.
//!
//! Like the web `inline-flex`, a link is one atomic inline box: in running text it never breaks inside. GPUI has no
//! inline boxes in a text flow, so a paragraph with links is a wrapping row of word runs and links (see the
//! kitchensink `Link/InlineInText` story). The web's `underline-offset-2` is not ported (GPUI places the underline).

use horizon_core::sp;
use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use horizon_core::components::text::exact_line;
use horizon_core::components::{Icon, IconName};
use horizon_core::interaction::{self, ControlState};
use horizon_core::{ActiveTheme, url};
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    label: SharedString,
    href: Option<SharedString>,
    /// `href` skips the allowlist ([`Link::href_unchecked`]).
    href_unchecked: bool,
    external: bool,
    muted: bool,
    state: Option<ControlState>,
    on_click: Option<ClickHandler>,
}

impl Link {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Link {
            id: id.into(),
            label: label.into(),
            href: None,
            href_unchecked: false,
            external: false,
            muted: false,
            state: None,
            on_click: None,
        }
    }

    /// URL opened with the platform's default handler on activation (unless `on_click` is set), when the allowlist
    /// in `horizon_core::url` passes it: `http://`, `https://` or `mailto:`. Relative paths, `#` anchors and other
    /// schemes do nothing; use `on_click` for in-app navigation.
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self.href_unchecked = false;
        self
    }

    /// Like [`Link::href`] without the allowlist: opens any URL (`file:`, custom app schemes, local paths) with the
    /// platform handler. Never use it with untrusted data.
    pub fn href_unchecked(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self.href_unchecked = true;
        self
    }

    /// Shows the external-link glyph (the web also opens a new tab).
    pub fn external(mut self, external: bool) -> Self {
        self.external = external;
        self
    }

    /// Quiet colour for secondary navigation.
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    /// Static hover or focused look (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Replaces opening `href`: in-app navigation.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Link { id, label, href, href_unchecked, external, muted, state, on_click } = self;
        let focus = interaction::focus(&id, window, cx);
        // The inherited size (a link takes the text size of where it sits), at its exact advance.
        let size: f32 = window.text_style().font_size.to_pixels(window.rem_size()).into();
        let text = exact_line(label.clone(), size, window);
        let theme = cx.theme();
        let c = &theme.color;
        let radius = theme.radius.chip;
        let hovered = state == Some(ControlState::Hover);
        let (fg, hover_fg) = if muted { (c.fg_muted, c.fg) } else { (c.accent_fg, c.accent_fg) };
        let ring = focus.visible || state == Some(ControlState::Focused);
        let activate: ClickHandler = match (on_click, href) {
            (Some(handler), _) => handler,
            (None, Some(href)) if href_unchecked => Rc::new(move |_, _, cx| cx.open_url(&href)),
            (None, Some(href)) => Rc::new(move |_, _, cx| {
                url::open_url(&href, cx);
            }),
            (None, None) => Rc::new(|_, _, _| {}),
        };

        div()
            .id(id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(4.))
            .rounded(px(radius))
            .text_color(if hovered { hover_fg } else { fg })
            .when(hovered, |this| this.underline())
            .when(state.is_none(), |this| this.hover(move |s| s.text_color(hover_fg).underline()))
            .cursor_pointer()
            .aria_label(label)
            .track_focus(&focus.handle)
            .on_click(move |event, window, cx| activate(event, window, cx))
            .child(text)
            .when(external, |this| this.child(Icon::new(IconName::ExternalLink).size(sp(14.))))
            .when(ring, |this| this.child(interaction::focus_ring(radius, c.focus_ring)))
    }
}
