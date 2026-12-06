//! `FileDrop` (web `inputs/FileDrop.tsx`; GPUIX `inputs/FileDrop.tsx`).
//!
//! A dashed drop zone: drop files from Finder (GPUI external drags, [`ExternalPaths`]), or press it (click, Enter,
//! Space while focused) to open the system file picker. [`FileDrop::on_files`] gets the absolute paths (one unless
//! [`FileDrop::multiple`]; filtered by [`FileDrop::accept`] extensions). Stateless: the owner drives
//! [`FileDrop::status`] and [`FileDrop::progress`].
//!
//! Web look: `relative flex flex-col items-center gap-1 rounded-hz-card border border-dashed px-4 py-6 text-center`;
//! a 20px icon (upload, or success / error), the title `text-hz-md font-medium`, the hint `text-hz-sm
//! text-hz-fg-subtle`. Per status: idle `border-line-strong` (hover `border-fg-subtle`), dragging `border-accent
//! bg-accent-tint` + accent icon, uploading `bg-inset` + a 2px progress bar on the bottom edge (`bg-line-soft` track,
//! `bg-hz-accent-fill` value), done / error the success / danger border, tint and icon. Disabled: 45%. Native GPUI
//! draws the dashed border itself (`border_dashed`), so this is one element where GPUIX needed eight.
//!
//! Drag-over is GPUI's own `drag_over::<ExternalPaths>` style (no view state): while files hover an idle, enabled zone
//! it shows the dragging look. Not ported: the web `hz-animate-pop-in` on entering the dragging look (a 180ms scale
//! from 96%); GPUI has no element transforms for a div.

use horizon_core::sp;
use crate::look::DISABLED;
use gpui::{
    App, CursorStyle, ElementId, ExternalPaths, Hsla, IntoElement, ParentElement, PathPromptOptions, RenderOnce,
    Role, SharedString, StyleRefinement, Styled, Window, div, prelude::*, px, relative,
};
use horizon_core::ActiveTheme;
use horizon_core::components::{IconName, icon_svg};
use horizon_core::components::text::web_text;
use horizon_core::interaction;
use std::path::PathBuf;
use std::rc::Rc;

/// Web `status`: the lifecycle of the drop zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FileDropStatus {
    #[default]
    Idle,
    /// The drag-over look, shown statically (GPUI shows it live while files hover an idle zone).
    Dragging,
    /// Locked, with the progress bar.
    Uploading,
    Done,
    Error,
}

type FilesHandler = Rc<dyn Fn(&[PathBuf], &mut Window, &mut App) + 'static>;

/// Group of the zone: the icon follows its drag-over state.
const GROUP: &str = "hz-file-drop";

#[derive(IntoElement)]
pub struct FileDrop {
    id: ElementId,
    title: Option<SharedString>,
    hint: Option<SharedString>,
    accept: Vec<SharedString>,
    multiple: bool,
    status: FileDropStatus,
    disabled: bool,
    progress: f32,
    on_files: Option<FilesHandler>,
    style: StyleRefinement,
}

impl FileDrop {
    /// An idle zone with no text. `id` is its element id and focus key.
    pub fn new(id: impl Into<ElementId>) -> Self {
        FileDrop {
            id: id.into(),
            title: None,
            hint: None,
            accept: Vec::new(),
            multiple: false,
            status: FileDropStatus::Idle,
            disabled: false,
            progress: 0.,
            on_files: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Comma-separated extensions (`".png,.jpg"`): drops and picks with other extensions are ignored. MIME types
    /// are not supported (GPUI hands over paths, not files).
    pub fn accept(mut self, accept: &str) -> Self {
        self.accept = accept
            .split(',')
            .map(|ext| ext.trim().to_lowercase())
            .filter(|ext| ext.starts_with('.'))
            .map(SharedString::from)
            .collect();
        self
    }

    /// Report every dropped or picked file instead of the first.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    pub fn status(mut self, status: FileDropStatus) -> Self {
        self.status = status;
        self
    }

    /// Faded to 45%, not focusable, ignores drops and presses.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 0-100, shown while uploading.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress;
        self
    }

    /// Absolute paths of dropped or picked files (web `File[]`). Not called while disabled or uploading, nor when no
    /// file passes `accept`.
    pub fn on_files(mut self, handler: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self {
        self.on_files = Some(Rc::new(handler));
        self
    }
}

impl Styled for FileDrop {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The paths `accept` lets through (all without `accept`), one unless `multiple`.
fn accepted(paths: &[PathBuf], accept: &[SharedString], multiple: bool) -> Vec<PathBuf> {
    let kept = paths.iter().filter(|path| {
        accept.is_empty() || {
            let name = path.to_string_lossy().to_lowercase();
            accept.iter().any(|ext| name.ends_with(ext.as_ref()))
        }
    });
    if multiple { kept.cloned().collect() } else { kept.take(1).cloned().collect() }
}

/// Filters `paths` and calls `handler` when anything is left.
fn emit(handler: &FilesHandler, paths: &[PathBuf], accept: &[SharedString], multiple: bool, window: &mut Window, cx: &mut App) {
    let kept = accepted(paths, accept, multiple);
    if !kept.is_empty() {
        handler(&kept, window, cx);
    }
}

impl RenderOnce for FileDrop {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let FileDrop { id, title, hint, accept, multiple, status, disabled, progress, on_files, style } = self;
        let uploading = status == FileDropStatus::Uploading;
        let locked = uploading || disabled;
        let focus = (!disabled).then(|| interaction::focus(&id, window, cx));
        let theme = cx.theme();
        let c = &theme.color;

        let (border, fill, icon_color): (Hsla, Option<Hsla>, Hsla) = match status {
            FileDropStatus::Idle => (c.line_strong, None, c.fg_subtle),
            FileDropStatus::Dragging => (c.accent, Some(c.accent_tint), c.accent),
            FileDropStatus::Uploading => (c.line_strong, Some(c.inset), c.fg_subtle),
            FileDropStatus::Done => (c.success, Some(c.success_tint), c.success_fg),
            FileDropStatus::Error => (c.danger, Some(c.danger_tint), c.danger_fg),
        };
        let icon = match status {
            FileDropStatus::Done => IconName::Success,
            FileDropStatus::Error => IconName::Error,
            _ => IconName::Upload,
        };
        let live = status == FileDropStatus::Idle && !disabled;
        let (accent, accent_tint, fg_subtle) = (c.accent, c.accent_tint, c.fg_subtle);
        let radius = theme.radius.card;
        let (md, sm) = (theme.text.md, theme.text.sm);
        let focus_ring =
            focus.as_ref().filter(|f| f.visible).map(|_| interaction::focus_ring(radius, c.focus_ring));
        let bar = uploading.then(|| {
            let accent_fill = theme.depth.accent.face.background().expect("accent fill is vertical");
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(2.))
                .rounded_b(px(radius))
                .overflow_hidden()
                .bg(c.line_soft)
                .child(div().h_full().w(relative(progress.clamp(0., 100.) / 100.)).bg(accent_fill))
        });

        let glyph = icon_svg(icon, px(20.))
            .text_color(icon_color)
            .when(live, |svg| svg.group_drag_over::<ExternalPaths>(GROUP, move |style| style.text_color(accent)));
        let (aria_label, aria_description) = (title.clone(), hint.clone());
        let title =
            title.map(|title| div().font_weight(gpui::FontWeight::MEDIUM).text_color(c.fg).child(web_text(title)));
        let hint = hint.map(|hint| {
            div().text_size(px(sm.size)).line_height(px(sm.line_height)).text_color(fg_subtle).child(web_text(hint))
        });

        let on_drop = on_files.clone().filter(|_| !locked).map(|handler| {
            let accept = accept.clone();
            move |paths: &ExternalPaths, window: &mut Window, cx: &mut App| {
                emit(&handler, paths.paths(), &accept, multiple, window, cx)
            }
        });
        let on_press = on_files.filter(|_| !locked).map(|handler| {
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                let prompt = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple,
                    prompt: None,
                });
                let (handler, accept) = (handler.clone(), accept.clone());
                window
                    .spawn(cx, async move |cx| {
                        if let Ok(Ok(Some(paths))) = prompt.await {
                            cx.update(|window, cx| emit(&handler, &paths, &accept, multiple, window, cx)).ok();
                        }
                    })
                    .detach();
            }
        });

        let mut zone = div()
            .id(id)
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .gap(sp(4.))
            .px(sp(16.))
            .py(sp(24.))
            .rounded(px(radius))
            .border_1()
            .border_dashed()
            .border_color(border)
            .when_some(fill, |this, fill| this.bg(fill))
            .text_size(px(md.size))
            .line_height(px(md.line_height))
            .text_center()
            .role(Role::Button)
            .when_some(aria_label, |this, label| this.aria_label(label))
            .when_some(aria_description, |this, description| this.aria_description(description))
            .cursor(if disabled {
                CursorStyle::OperationNotAllowed
            } else if uploading {
                CursorStyle::Arrow
            } else {
                CursorStyle::PointingHand
            })
            .when(disabled, |this| this.opacity(DISABLED))
            .when_some(focus.as_ref(), |this, focus| this.track_focus(&focus.handle))
            .when(live, |this| {
                this.group(GROUP)
                    .hover(move |style| style.border_color(fg_subtle))
                    .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(accent).bg(accent_tint))
            })
            .when_some(on_drop, |this, on_drop| this.on_drop(on_drop))
            .when_some(on_press, |this, on_press| this.on_click(on_press))
            .child(glyph)
            .children(title)
            .children(hint)
            .children(focus_ring);
        zone.style().refine(&style);
        // Web: the zone sits in a `relative w-full` wrapper that also holds the progress bar on its bottom edge.
        div().relative().w_full().child(zone).children(bar)
    }
}
