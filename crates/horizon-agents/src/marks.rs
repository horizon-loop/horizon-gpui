//! Small status glyphs the agent components share. Everything else shared lives in `horizon_chat::look`.

use horizon_core::sp;
use gpui::{Hsla, IntoElement, PathBuilder, PathStyle, StrokeOptions, Styled, canvas, point, px};
use horizon_core::components::text::web_text;
use lyon_tessellation::{LineCap, LineJoin};

/// The plan "draw check" glyph (web PlanChecklist `DrawCheck`: `M5 12.5 9.5 17 19 7.5` in a 24 box, stroke 3.5,
/// round caps and joins) at `size` px, painted as one path. Lucide's Check is a thinner 2-unit stroke.
pub fn check_mark(size: f32, color: Hsla) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            let k = size / 24.;
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x * k), bounds.origin.y + px(y * k));
            let width = 3.5 * k;
            let options =
                StrokeOptions::default().with_line_width(width).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round);
            let mut path = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(options));
            path.move_to(at(5., 12.5));
            path.line_to(at(9.5, 17.));
            path.line_to(at(19., 7.5));
            path.build().ok()
        },
        move |_, path, window, _| {
            if let Some(path) = path {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(size))
    .flex_none()
}

/// A Card's title row with a leading icon (web Card `title` = `flex items-center gap-1.5` icon + text, in the
/// `truncate text-hz-md font-semibold` title slot), and optional actions on the right (`flex shrink-0 gap-1`).
/// Core's Card takes a plain string title, so these cards render their header as the first child.
pub fn card_title(
    icon: horizon_core::components::IconName,
    icon_color: Hsla,
    title: gpui::SharedString,
    actions: Option<gpui::AnyElement>,
    theme: &horizon_core::Theme,
) -> gpui::Div {
    use gpui::{FontWeight, ParentElement, div, prelude::FluentBuilder};
    use horizon_core::components::Icon;
    let t = theme.text.md;
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(sp(12.))
        .child(
            div()
                .flex()
                .min_w_0()
                .items_center()
                .gap(sp(6.))
                .text_size(px(t.size))
                .line_height(px(t.line_height))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.color.fg)
                .child(Icon::new(icon).size(sp(16.)).color(icon_color))
                .child(div().min_w_0().truncate().child(web_text(title))),
        )
        .when_some(actions, |this, actions| this.child(div().flex().flex_none().items_center().gap(sp(4.)).child(actions)))
}
