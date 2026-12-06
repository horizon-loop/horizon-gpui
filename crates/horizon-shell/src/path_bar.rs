//! `PathBar` (web `shell/PathBar.tsx`; GPUIX `shell/PathBar.tsx`): the code location above the editor (module,
//! package, file, symbol). Not interactive.
//!
//! Web: `flex h-7 shrink-0 items-center border-y border-hz-line-soft px-4 text-hz-sm text-hz-fg-muted`; segments
//! `flex min-w-0 items-center gap-1.5`, a 12px `fg-subtle` chevron between them, a 14px file icon (or a custom
//! icon), the label truncating; the last segment (the current location) is `fg`.

use horizon_core::sp;
use gpui::{
    App, IntoElement, ParentElement, Refineable, RenderOnce, SharedString, StyleRefinement, Styled, Window, div,
    prelude::*, px,
};
use horizon_core::components::text::exact_line;
use horizon_core::components::{FileIcon, FileKind, Icon, IconName};
use horizon_core::ActiveTheme;

/// One path segment.
#[derive(Clone, Debug, PartialEq)]
pub struct PathSegment {
    pub label: SharedString,
    pub kind: Option<FileKind>,
    pub icon: Option<IconName>,
}

impl PathSegment {
    pub fn new(label: impl Into<SharedString>) -> Self {
        PathSegment { label: label.into(), kind: None, icon: None }
    }

    /// File icon by kind (14px).
    pub fn kind(mut self, kind: FileKind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// A custom icon instead of a file icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

#[derive(IntoElement)]
pub struct PathBar {
    segments: Vec<PathSegment>,
    style: StyleRefinement,
}

impl PathBar {
    pub fn new(segments: impl IntoIterator<Item = PathSegment>) -> Self {
        PathBar { segments: segments.into_iter().collect(), style: StyleRefinement::default() }
    }
}

impl Styled for PathBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for PathBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let sm_size = cx.theme().text.sm.size;
        // Labels at their exact advance (GPUI ceils text widths; the path would drift a px per segment).
        let labels: Vec<gpui::Div> =
            self.segments.iter().map(|s| exact_line(s.label.clone(), sm_size, window)).collect();
        let theme = cx.theme();
        let c = theme.color;
        let sm = theme.text.sm;
        let count = self.segments.len();
        let segments = self.segments.into_iter().zip(labels).enumerate().map(|(i, (s, label))| {
            let icon = match (s.icon, s.kind) {
                (Some(icon), _) => Some(Icon::new(icon).size(sp(14.)).into_any_element()),
                (None, Some(kind)) => Some(FileIcon::new(kind).size(14.).into_any_element()),
                (None, None) => None,
            };
            div()
                .flex()
                .min_w_0()
                .items_center()
                .gap(sp(6.))
                .when(i + 1 == count, |this| this.text_color(c.fg))
                .when(i > 0, |this| this.child(Icon::new(IconName::ChevronRight).size(sp(12.)).color(c.fg_subtle)))
                .children(icon)
                .child(div().flex().min_w_0().overflow_hidden().child(label))
        });
        let mut root = div()
            .flex()
            .flex_none()
            .items_center()
            .h(sp(28.))
            .border_y_1()
            .border_color(c.line_soft)
            .px(sp(16.))
            .text_size(px(sm.size))
            .line_height(px(sm.line_height))
            .text_color(c.fg_muted);
        root.style().refine(&self.style);
        root.child(div().flex().min_w_0().items_center().gap(sp(6.)).children(segments))
    }
}
