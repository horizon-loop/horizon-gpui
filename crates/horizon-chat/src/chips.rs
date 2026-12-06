//! Small AI pieces: `AttachmentChip` (web `ai/AttachmentChip.tsx`), `SourceChip` (`ai/SourceChip.tsx`) and the
//! streaming `Caret` (`ai/Caret.tsx`).

use horizon_core::sp;
use crate::look::tabular;
use crate::types::{Attachment, format_tokens};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, CursorStyle, Div, ElementId, FocusHandle, Hsla, IntoElement,
    ParentElement, Render, RenderOnce, SharedString, Stateful, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use horizon_core::components::text::web_text;
use horizon_core::components::{FileIcon, Icon, IconName, Text, TextSize};
use horizon_core::surface::Surface;
use horizon_core::{ActiveTheme, interaction, motion, url};
use std::time::Duration;

type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One attachment: file icon, name, token count (or size); with `on_remove` it ends in a remove button.
///
/// Web: `inline-flex h-6 max-w-56 items-center gap-1.5 rounded-hz-key bg-hz-key text-hz-sm text-hz-fg
/// shadow-hz-key` (the keycap material, as secondary buttons), `px-2` (`pl-2 pr-1` removable); the count
/// `text-hz-fg-subtle hz-tabular`; remove button `size-4
/// rounded-full text-hz-fg-subtle hover:text-hz-fg` with a 12px close glyph.
#[derive(IntoElement)]
pub struct AttachmentChip {
    attachment: Attachment,
    disabled: bool,
    remove_focus: Option<FocusHandle>,
    on_remove: Option<Handler>,
}

impl AttachmentChip {
    pub fn new(attachment: Attachment) -> Self {
        AttachmentChip { attachment, disabled: false, remove_focus: None, on_remove: None }
    }

    /// Shows the remove button (click, or Enter/Space when focused). Its element id is `("remove", attachment.id)`.
    pub fn on_remove(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Box::new(handler));
        self
    }

    /// Use this focus handle for the remove button (hosts that move focus between chips). Make it a tab stop.
    pub fn remove_focus(mut self, handle: FocusHandle) -> Self {
        self.remove_focus = Some(handle);
        self
    }

    /// Disables the remove button.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for AttachmentChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let AttachmentChip { attachment: a, disabled, remove_focus, on_remove } = self;
        let removable = on_remove.is_some();
        let remove_id = ElementId::NamedChild(std::sync::Arc::new(ElementId::Name(a.id.clone())), "remove".into());
        let focus = on_remove.as_ref().filter(|_| !disabled).map(|_| match remove_focus {
            Some(handle) => interaction::Focus { visible: handle.is_focused(window) && window.last_input_was_keyboard(), handle },
            None => interaction::focus(&remove_id, window, cx),
        });
        let theme = cx.theme();
        let c = &theme.color;
        let (fg, subtle, ring) = (c.fg, c.fg_subtle, c.focus_ring);
        let (sm, radius) = (theme.text.sm, theme.radius.key);
        let count: Option<SharedString> = match (a.tokens, &a.size) {
            (Some(tokens), _) => Some(format_tokens(tokens as f64).into()),
            (None, Some(size)) => Some(size.clone()),
            _ => None,
        };
        let remove = on_remove.map(|handler| {
            let button = div()
                .id(remove_id)
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(sp(16.))
                .rounded_full()
                .text_color(subtle)
                .child(Icon::new(IconName::Close).size(sp(12.)));
            match focus {
                Some(focus) => button
                    .track_focus(&focus.handle)
                    .hover(move |s| s.text_color(fg))
                    .on_click(handler)
                    .when(focus.visible, |this| this.child(interaction::focus_ring(8., ring))),
                None => button.opacity(0.45).cursor(CursorStyle::OperationNotAllowed),
            }
        });
        Surface::on(div(), theme.depth.key.clone(), radius)
            .height(24.)
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(6.))
            .max_w(sp(224.))
            .min_w_0()
            .pl(sp(8.))
            .pr(sp(if removable { 4. } else { 8. }))
            .text_size(px(sm.size))
            .line_height(px(sm.line_height))
            .text_color(fg)
            .whitespace_nowrap()
            .child(FileIcon::new(a.file_kind()))
            .child(div().min_w_0().overflow_hidden().text_ellipsis().child(web_text(a.name.clone())))
            .children(count.map(|count| div().flex_none().text_color(subtle).font_features(tabular()).child(web_text(count))))
            .children(remove)
    }
}

/// A source pill: a link when `horizon_core::url::is_openable_url` passes the url (http, https, mailto; opened with
/// the platform's URL handler), plain otherwise (relative, `#` and other schemes too). `body` styles the pill (the
/// web passes its class); links add a `hover` wash.
#[derive(IntoElement)]
pub struct SourceChip {
    id: ElementId,
    url: Option<SharedString>,
    body: Div,
}

impl SourceChip {
    pub fn new(id: impl Into<ElementId>, url: Option<SharedString>, body: Div) -> Self {
        SourceChip { id: id.into(), url, body }
    }
}

impl RenderOnce for SourceChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let SourceChip { id, url, body } = self;
        let Some(url) = url.filter(|url| url::is_openable_url(url)) else {
            return body.into_any_element();
        };
        let focus = interaction::focus(&id, window, cx);
        let (hover, ring) = (cx.theme().color.hover, cx.theme().color.focus_ring);
        let link: Stateful<Div> = body.id(id);
        link.track_focus(&focus.handle)
            .relative()
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(move |_, _, cx| {
                url::open_url(&url, cx);
            })
            .when(focus.visible, |this| this.child(interaction::focus_ring(999., ring)))
            .into_any_element()
    }
}

/// Web Caret: `ml-0.5 inline-block h-4 w-0.5 translate-y-0.5 bg-hz-ai-2` (2 x 16 px).
pub const CARET_W: f32 = 2.;
pub const CARET_H: f32 = 16.;
/// Web `hz-animate-caret`: 1.05 s, `steps(1)`, visible for the first half.
const BLINK: Duration = Duration::from_millis(1050);

/// The 2px streaming caret. Solid while text arrives; `idle` blinks (waiting for the first token) in a tiny isolated
/// view (frames only while it is shown; none under reduced motion, where it stays solid).
#[derive(IntoElement)]
pub struct Caret {
    id: ElementId,
    idle: bool,
}

impl Caret {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Caret { id: id.into(), idle: false }
    }

    pub fn idle(mut self, idle: bool) -> Self {
        self.idle = idle;
        self
    }
}

impl RenderOnce for Caret {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = cx.theme().color.ai_2;
        if !self.idle || motion::reduced(cx) {
            return caret_bar(color).into_any_element();
        }
        let style = StyleRefinement::default().w(px(CARET_W)).h(px(CARET_H)).flex_none();
        motion::isolated(self.id, style, window, cx, |_| BlinkView, |_| false)
    }
}

/// The solid caret bar (no layout offsets; place it with `ml(2)` / `mt(2)` as the web's `ml-0.5 translate-y-0.5`).
pub fn caret_bar(color: Hsla) -> Div {
    div().flex_none().w(px(CARET_W)).h(px(CARET_H)).bg(color)
}

struct BlinkView;

impl Render for BlinkView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color = cx.theme().color.ai_2;
        caret_bar(color).with_animation("caret-blink", Animation::new(BLINK).repeat(), |bar, t| {
            bar.opacity(if t < 0.5 { 1. } else { 0. })
        })
    }
}

/// Numbered citation pill of StreamedAnswer: web `inline-flex h-6 max-w-56 items-center gap-1.5 rounded-full
/// bg-hz-hover-2 px-2 text-hz-sm text-hz-fg`; number `size-4 rounded-full bg-hz-inset text-hz-xs font-medium
/// text-hz-fg-muted hz-tabular`.
pub fn citation_chip(id: impl Into<ElementId>, number: SharedString, title: SharedString, url: Option<SharedString>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let c = &theme.color;
    let sm = theme.text.sm;
    let body = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(sp(6.))
        .h(sp(24.))
        .max_w(sp(224.))
        .min_w_0()
        .px(sp(8.))
        .rounded_full()
        .bg(c.hover_2)
        .text_size(px(sm.size))
        .line_height(px(sm.line_height))
        .text_color(c.fg)
        .whitespace_nowrap()
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(sp(16.))
                .rounded_full()
                .bg(c.inset)
                .child(Text::new(number).size(TextSize::Xs).weight(gpui::FontWeight::MEDIUM).color(c.fg_muted)),
        )
        .child(div().min_w_0().overflow_hidden().text_ellipsis().child(web_text(title)));
    SourceChip::new(id, url, body).into_any_element()
}
