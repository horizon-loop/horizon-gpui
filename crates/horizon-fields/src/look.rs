//! Look pieces the fields share where core's `Well` does not fit (other radius or padding): the focused field glow
//! and the validation ring, painted like core's `Well` does (absolute border layers outside the box: a GPUI spread
//! shadow keeps the box radius, CSS grows it).

use gpui::{App, Div, Entity, Hsla, SharedString, Styled, Window, div, px};
use gpui_base::input::{InputEditorStyle, InputState, TextareaState};
use horizon_core::{ActiveTheme, ThemeName};

/// Web `opacity-45` on disabled controls.
pub(crate) const DISABLED_OPACITY: f32 = 0.45;

/// An absolute layer `outset` px outside the box with a `width` border, corners following the box's.
pub(crate) fn outline(radius: f32, outset: f32, width: f32, color: Hsla) -> Div {
    let o = px(-outset);
    div().absolute().top(o).bottom(o).left(o).right(o).rounded(px(radius + outset)).border(px(width)).border_color(color)
}

/// `--hz-shadow-focus`: a 4px glow at 16% and a 1px ring at 60% of the focus colour, outside the box.
pub(crate) fn field_focus_layers(radius: f32, ring: Hsla) -> [Div; 2] {
    [outline(radius, 4., 3., ring.opacity(0.16)), outline(radius, 1., 1., ring.opacity(0.6))]
}

/// Web `ring-2 ring-hz-<validation>`: 2px outside the box.
pub(crate) fn validation_ring(radius: f32, color: Hsla) -> Div {
    outline(radius, 2., 2., color)
}

/// Projects the theme and placeholder onto a gpui-base editor, once per change (core `TextField::sync_editor`):
/// placeholder `fg-subtle`, caret `fg`, selection `selection-text`.
#[derive(Default)]
pub(crate) struct EditorSync {
    styled_for: Option<(ThemeName, bool)>,
    placeholder: Option<SharedString>,
}

/// Generates `sync_*` for one gpui-base state alias (`InputBaseState` itself is private to gpui-base).
macro_rules! sync_fn {
    ($name:ident, $state:ty) => {
        pub(crate) fn $name(&mut self, input: &Entity<$state>, placeholder: &SharedString, window: &mut Window, cx: &mut App) {
            if let Some(style) = self.style_change(cx) {
                input.update(cx, |input, _| input.set_editor_style(style));
            }
            if self.placeholder.as_ref() != Some(placeholder) {
                self.placeholder = Some(placeholder.clone());
                let placeholder = placeholder.clone();
                input.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
            }
        }
    };
}

impl EditorSync {
    sync_fn!(sync_input, InputState);
    sync_fn!(sync_textarea, TextareaState);

    fn style_change(&mut self, cx: &App) -> Option<InputEditorStyle> {
        let theme = cx.theme();
        let key = (theme.name, theme.glass);
        if self.styled_for == Some(key) {
            return None;
        }
        self.styled_for = Some(key);
        Some(InputEditorStyle {
            foreground: theme.color.fg,
            muted_foreground: theme.color.fg_subtle,
            selection: theme.color.selection_text,
            caret: theme.color.fg,
            ..InputEditorStyle::default()
        })
    }
}
