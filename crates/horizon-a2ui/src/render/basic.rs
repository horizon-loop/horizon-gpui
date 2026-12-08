//! The Basic Catalog's 18 components drawn with HorizonUI. The HorizonUI catalog keeps these names and props and
//! adds a few to Button, Card, Divider, Slider, Tabs and TextField; those are read here too.
//!
//! Spacing, as the web renderer (`views.tsx`): layout containers (Row, Column, List) have no padding and a 12px gap
//! (`gap ?? 3`); a Row centres its children unless told otherwise. Card pads with the card scale (16 by default).
//! GPUI has no media player, so Video and AudioPlayer draw a media row that opens the URL in the platform player.

use horizon_core::sp;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ObjectFit, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, img, px,
};
use horizon_actions::ToggleButton;
use horizon_chat::Markdown;
use horizon_choice::prelude::*;
use horizon_core::prelude::*;
use horizon_fields::prelude::*;
use horizon_navigation::prelude::*;
use horizon_overlays::prelude::*;
use serde_json::Value;

use super::{A2uiSurface, Node, icon_for};
use crate::locale::{DateLocale, MomentKind};

/// Layout gap between the children of Row, Column and List (web `gap ?? 3`: HorizonUI's Stack and Inline step 3).
const GAP: f32 = 12.;
/// The gap between the chips or the check boxes of a ChoicePicker (web `Inline gap={2}`, `Stack gap={2}`).
const OPTION_GAP: f32 = 8.;

pub fn render(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> Option<AnyElement> {
    let element = match node.component.as_str() {
        "Text" => text(node, cx),
        "Image" => image(node, cx),
        "Icon" => icon(node, cx),
        "Video" | "AudioPlayer" => media(node, cx),
        "Row" => flex_container(view, node, false, window, cx),
        "Column" => flex_container(view, node, true, window, cx),
        "List" => list(view, node, window, cx),
        "Card" => card(view, node, window, cx),
        "Tabs" => tabs(view, node, window, cx),
        "Divider" => divider(node),
        "Modal" => modal(view, node, window, cx),
        "Button" => button(view, node),
        "TextField" => text_field(view, node, window, cx),
        "CheckBox" => check_box(view, node),
        "ChoicePicker" => choice_picker(view, node, window, cx),
        "Slider" => slider(view, node, window, cx),
        "DateTimeInput" => date_time(view, node, window, cx),
        _ => return None,
    };
    Some(element)
}

/// Markdown markers that make `Text` worth a markdown pass.
fn looks_like_markdown(text: &str) -> bool {
    text.contains(['*', '`', '[', '_', '\n'])
        || text.starts_with(['#', '>', '-'])
        || text.chars().next().is_some_and(|c| c.is_ascii_digit()) && text.contains(". ")
}

fn text(node: &Node, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let content = node.text("text");
    if node.str("variant") == Some("caption") {
        return Text::new(content).size(TextSize::Sm).color(cx.theme().color.fg_muted).into_any_element();
    }
    if looks_like_markdown(&content) {
        // Web `views.tsx`: `<Markdown className="text-inherit">`, coloured by where it sits (muted in a tab panel).
        return Markdown::new(node.eid("md"), content).inherit_color().into_any_element();
    }
    // Web `views.tsx`: plain text is `text-hz-md` (14/20), its colour from where it sits.
    Text::new(content).size(TextSize::Md).into_any_element()
}

/// `http(s)://host/...`, `data:` and same-host relative paths, after trimming (the Basic Catalog's media URL rules).
/// Tabs and line breaks inside the URL, which browsers drop before parsing (`ht\ttps://`, `/\t/host`), reject it.
pub fn media_url(url: &str) -> Option<&str> {
    let url = url.trim_matches(|c: char| c.is_whitespace() || c.is_control());
    if url.is_empty() || url.contains(['\t', '\n', '\r']) {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")) {
        return rest.split(['/', '?', '#']).next().is_some_and(|host| !host.is_empty()).then_some(url);
    }
    if lower.starts_with("data:") {
        return Some(url);
    }
    let has_scheme = lower.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    let protocol_relative = url.replace('\\', "/").starts_with("//");
    (!has_scheme && !protocol_relative).then_some(url)
}

fn image(node: &Node, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let theme = cx.theme();
    let (width, height, radius): (Option<f32>, f32, f32) = match node.str("variant") {
        Some("icon") => (Some(24.), 24., theme.radius.chip),
        Some("avatar") => (Some(40.), 40., 20.),
        Some("smallFeature") => (Some(100.), 100., theme.radius.control),
        Some("largeFeature") => (None, 400., theme.radius.card),
        Some("header") => (None, 200., 0.),
        _ => (None, 200., theme.radius.card),
    };
    let fit = match node.str("fit") {
        Some("contain") => ObjectFit::Contain,
        Some("cover") => ObjectFit::Cover,
        Some("none") => ObjectFit::None,
        Some("scaleDown") => ObjectFit::ScaleDown,
        _ if node.str("variant") == Some("header") => ObjectFit::Cover,
        _ => ObjectFit::Fill,
    };
    let fallback_bg = theme.color.inset;
    let frame = div().flex_none().h(px(height)).rounded(px(radius)).overflow_hidden().bg(fallback_bg);
    let frame = match width {
        Some(width) => frame.w(px(width)),
        None => {
            frame.w_full().max_w(px(if node.str("variant") == Some("mediumFeature") || node.str("variant").is_none() {
                300.
            } else {
                10_000.
            }))
        }
    };
    let url = node.text("url");
    let Some(url) = media_url(&url).map(|url| SharedString::from(url.to_owned())) else {
        return frame.into_any_element();
    };
    let fallback_icon = theme.color.fg_subtle;
    frame
        .child(img(url).size_full().object_fit(fit).with_fallback(move || {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(IconName::Image).size(sp(20.)).color(fallback_icon))
                .into_any_element()
        }))
        .into_any_element()
}

fn icon(node: &Node, cx: &mut Context<A2uiSurface>) -> AnyElement {
    // Web: `text-hz-fg`, 20px.
    let name = node.str("name").and_then(icon_for).unwrap_or(IconName::Circle);
    Icon::new(name).size(sp(20.)).color(cx.theme().color.fg).into_any_element()
}

fn media(node: &Node, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let theme = cx.theme();
    let url = node.text("url");
    let label = node.opt_text("description").unwrap_or_else(|| {
        let host = url.split("://").nth(1).and_then(|rest| rest.split('/').next()).unwrap_or(&url);
        SharedString::from(format!("{} · {host}", if node.component == "Video" { "Video" } else { "Audio" }))
    });
    let link = media_url(&url).filter(|url| url.starts_with("http")).map(str::to_owned);
    // Card with padding 12 around a 32px row: icon key, label, open button (radius 12 card, 8 controls).
    div()
        .flex()
        .items_center()
        .gap(sp(12.))
        .p(sp(12.))
        .w_full()
        .rounded(px(theme.radius.card))
        .bg(theme.color.inset)
        .child(
            Icon::new(if node.component == "Video" { IconName::Play } else { IconName::Mic })
                .size(sp(16.))
                .color(theme.color.fg_muted),
        )
        .child(div().flex_1().min_w_0().child(Text::new(label).truncate()))
        .when_some(link, |row, link| {
            row.child(
                Button::new(node.eid("open"), "Open")
                    .size(Size::Sm)
                    .variant(ButtonVariant::Ghost)
                    .trailing(IconName::ExternalLink)
                    .on_click(move |_, _, cx| cx.open_url(&link)),
            )
        })
        .into_any_element()
}

fn justify(base: Div, value: Option<&str>) -> Div {
    match value {
        Some("center") => base.justify_center(),
        Some("end") => base.justify_end(),
        Some("spaceBetween") => base.justify_between(),
        Some("spaceAround") => base.justify_around(),
        Some("spaceEvenly") => base.justify_evenly(),
        _ => base.justify_start(),
    }
}

fn align(base: Div, value: Option<&str>) -> Div {
    match value {
        Some("start") => base.items_start(),
        Some("center") => base.items_center(),
        Some("end") => base.items_end(),
        _ => base.items_stretch(),
    }
}

fn flex_container(
    view: &mut A2uiSurface,
    node: &Node,
    column: bool,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> AnyElement {
    // HorizonUI `gap` is in 4px steps (web Tailwind scale 0 1 2 3 4 6 8); the Basic Catalog has none: 8px.
    let gap = node.number("gap").map_or(GAP, |steps| steps.clamp(0., 8.) as f32 * 4.);
    let base = div().flex().min_w_0().gap(sp(gap));
    let base = if column { base.flex_col() } else { base.flex_row().w_full() };
    let base = if node.flag("wrap") { base.flex_wrap() } else { base };
    let base = align(justify(base, node.str("justify")), node.str("align").or((!column).then_some("center")));
    let children = view.slot(node, "children", window, cx);
    let nodes = node.slot("children");
    if !column && !node.flag("wrap") && unweighted(nodes) && nodes.iter().any(|child| field_basis(child).is_some()) {
        // The web's row (HorizonUI `Inline`): each child a flex item at its max-content width, none growing, all
        // shrinking in proportion when the row overflows. Taffy does that already, but a GPUI field fills its width
        // where an `<input>` is as wide as 20 characters: a child whose width a field sets gets that as its basis.
        let cells = nodes.iter().zip(children).map(|(child, element)| match field_basis(child) {
            Some(basis) => div().flex().flex_col().flex_basis(sp(basis)).child(element).into_any_element(),
            None => element,
        });
        return base.children(cells).into_any_element();
    }
    if column || !grows_text(node) {
        return base.children(children).into_any_element();
    }
    // A Row of one text beside fixed pieces (a heading beside badges or buttons): the text takes the room the others
    // leave, as a browser lays out text at its max-content width. Without this GPUI's Markdown shrinks against the
    // others, and a nested Row (full width) takes the whole line. The others keep their content width.
    let cells = node.slot("children").iter().zip(children).map(|(child, element)| {
        let cell = if is_text(child) { div().flex().flex_col().flex_1().min_w_0() } else { div().flex().flex_none() };
        cell.child(element).into_any_element()
    });
    base.children(cells).into_any_element()
}

fn is_text(node: &Node) -> bool {
    matches!(node.component.as_str(), "Text" | "Markdown")
}

/// No child has a `weight` (OpenUI Lang has none: its rows are always this).
fn unweighted(children: &[Node]) -> bool {
    children.iter().all(|child| child.number("weight").is_none_or(|weight| weight <= 0.))
}

/// The width a single-line field gives the subtree as a web flex item: an `<input>` is 20 characters of its font
/// whatever it holds (HTML's default `size`), 166px of `text-hz-md` in Chromium, so the well is 190 with its 12 + 12
/// padding; 24 more with a leading icon, 28 with the clear button. A column takes its widest such child. `None` where
/// the subtree's own content sets its width (horizon-native `a2uiInputBasis`).
fn field_basis(node: &Node) -> Option<f32> {
    match node.component.as_str() {
        "TextField" if node.str("variant") != Some("longText") => {
            let leading = node.str("leading").and_then(icon_for).map_or(0., |_| 24.);
            let clear = if node.flag("clearable") && !node.text("value").is_empty() { 28. } else { 0. };
            Some(190. + leading + clear)
        }
        "Column" => node.slot("children").iter().filter_map(field_basis).reduce(f32::max),
        _ => None,
    }
}

/// A start- or spaceBetween-justified, unwrapped Row with exactly one text child and no weights.
fn grows_text(node: &Node) -> bool {
    let children = node.slot("children");
    matches!(node.str("justify"), None | Some("start") | Some("spaceBetween"))
        && !node.flag("wrap")
        && children.iter().filter(|child| is_text(child)).count() == 1
        && unweighted(children)
}

fn list(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    // Web: a plain flexbox with the layout gap; a horizontal List wraps.
    let horizontal = node.str("direction") == Some("horizontal");
    let children = view.slot(node, "children", window, cx);
    let items = div().flex().gap(sp(GAP)).min_w_0();
    let items = if horizontal { items.flex_row().flex_wrap() } else { items.flex_col() };
    align(items, node.str("align")).children(children).into_any_element()
}

fn card(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let padding = match node.str("padding") {
        Some("none") => CardPadding::None,
        Some("sm") => CardPadding::Sm,
        Some("lg") => CardPadding::Lg,
        _ => CardPadding::Md,
    };
    let mut card = Card::new(node.eid("card")).padding(padding);
    if let Some(elevation) = node.number("elevation") {
        card = card.elevation(elevation.clamp(0., 4.) as u8);
    }
    if let Some(title) = node.opt_text("title") {
        card = card.title(title);
    }
    if let Some(description) = node.opt_text("description") {
        card = card.description(description);
    }
    if let Some(actions) = node.first("actions").cloned() {
        card = card.actions(view.child(&actions, window, cx));
    }
    if let Some(footer) = node.first("footer").cloned() {
        card = card.footer(view.child(&footer, window, cx));
    }
    card = card.interactive(node.flag("interactive")).disabled(node.flag("disabled"));
    if let Some(on_click) = view.action(node, "onClick") {
        card = card.interactive(true).on_click(move |_, window, cx| on_click(window, cx));
    }
    card.children(view.slot(node, "child", window, cx)).into_any_element()
}

fn tabs(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let titles: Vec<SharedString> = node
        .get("tabs")
        .and_then(Value::as_array)
        .map(|tabs| tabs.iter().map(|tab| SharedString::from(crate::functions::to_text(&tab["title"]))).collect())
        .unwrap_or_default();
    let selected =
        view.local(node, "selected").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| "0".into());
    let select = view.set_local(node, "selected");
    let children = node.slot("tabs").to_vec();
    let mut widget = Tabs::new(node.eid("tabs"))
        .items(
            titles
                .iter()
                .enumerate()
                .map(|(index, title)| TabItem::new(SharedString::from(index.to_string()), title.clone())),
        )
        .value(SharedString::from(selected.clone()))
        .on_value_change(move |value, window, cx| select(Value::String(value.to_string()), window, cx));
    if node.str("variant") == Some("pill") {
        widget = widget.variant(TabsVariant::Pill);
    }
    if node.str("size") == Some("sm") {
        widget = widget.size(TabsSize::Sm);
    }
    // A panel per tab, as the web's (each takes the column's gap; an inactive one is empty). Only the selected tab's
    // child is built.
    let index: usize = selected.parse().unwrap_or(0);
    for tab in 0..titles.len() {
        let mut panel = TabPanel::new(SharedString::from(tab.to_string()));
        if tab == index
            && let Some(child) = children.get(index)
        {
            panel = panel.child(view.child(child, window, cx));
        }
        widget = widget.panel(panel);
    }
    widget.into_any_element()
}

fn divider(node: &Node) -> AnyElement {
    let mut divider = if node.str("axis") == Some("vertical") { Divider::vertical() } else { Divider::horizontal() };
    if node.str("variant") == Some("dashed") {
        divider = divider.dashed();
    }
    if let Some(label) = node.opt_text("label") {
        divider = divider.label(label);
    }
    divider.into_any_element()
}

fn modal(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let trigger = match node.first("trigger").cloned() {
        Some(trigger) => view.child(&trigger, window, cx),
        None => div().into_any_element(),
    };
    let content = node.first("content").cloned();
    let this = view.this.clone();
    let trigger_id = node.eid("trigger");
    Dialog::new(node.eid("modal"))
        .body(move |_, window, cx| {
            let Some(content) = &content else { return div().into_any_element() };
            this.update(cx, |view, cx| view.child(content, window, cx)).unwrap_or_else(|_| div().into_any_element())
        })
        .trigger_with(move |dialog| {
            // The trigger opens the dialog (A2UI: the modal intercepts taps on its trigger).
            div().id(trigger_id).on_click(move |_, window, cx| dialog.open(window, cx)).child(trigger)
        })
        .into_any_element()
}

fn button(view: &mut A2uiSurface, node: &Node) -> AnyElement {
    let child = node.first("child");
    let label = node.opt_text("label").or_else(|| child.and_then(Node::label)).unwrap_or_default();
    let variant = match node.str("variant") {
        Some("primary") => ButtonVariant::Primary,
        Some("accent") => ButtonVariant::Accent,
        Some("borderless" | "ghost") => ButtonVariant::Ghost,
        Some("soft") => ButtonVariant::Soft,
        Some("danger") => ButtonVariant::Danger,
        Some("ai") => ButtonVariant::Ai,
        _ => ButtonVariant::Secondary,
    };
    let size = match node.str("size") {
        Some("sm") => Size::Sm,
        Some("lg") => Size::Lg,
        _ => Size::Md,
    };
    // Failing checks disable the button (A2UI button validation).
    let disabled = node.flag("disabled") || !node.resolved.is_valid();
    let mut button = Button::new(node.eid("button"), label.clone())
        .variant(variant)
        .size(size)
        .disabled(disabled)
        .loading(node.flag("loading"))
        .full_width(node.flag("fullWidth"));
    if let Some(icon) = node.str("leading").and_then(icon_for).or_else(|| child.and_then(Node::icon)) {
        button = button.leading(icon);
    }
    if label.is_empty()
        && let Some(name) = node.resolved.a11y.label.clone().or_else(|| node.str("leading").map(str::to_owned))
    {
        button = button.aria_label(SharedString::from(name));
    }
    if let Some(action) = view.action(node, "action") {
        button = button.on_click(move |_, window, cx| action(window, cx));
    }
    button.into_any_element()
}

/// Check failures as a field validation state and its first message.
fn validation(node: &Node) -> (Validation, Option<SharedString>) {
    let errors = node.resolved.messages();
    if let Some(message) = errors.first() {
        return (Validation::Error, Some(message.clone().into()));
    }
    match node.resolved.notices().first() {
        Some(message) => (Validation::Warning, Some(message.clone().into())),
        None => (Validation::None, None),
    }
}

fn form_field(node: &Node, label_key: &str, control: AnyElement) -> AnyElement {
    let (state, message) = validation(node);
    let mut field = FormField::new().validation(state);
    if let Some(label) = node.opt_text(label_key) {
        field = field.label(label);
    }
    if let Some(message) = message {
        field = field.message(message);
    }
    field.child(control).into_any_element()
}

fn text_field(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let value: SharedString = crate::functions::to_text(&view.value(node, "value")).into();
    let (state, _) = validation(node);
    let write = view.writer(node, "value");
    let placeholder = node.text("placeholder");
    let disabled = node.flag("disabled");
    let control = if node.str("variant") == Some("longText") {
        let area = view.widget(node, "area", window, cx, |window, cx| {
            let write = write.clone();
            TextArea::new(node.eid("area"), window, cx)
                .default_value(value.clone())
                .placeholder(placeholder.clone())
                .min_rows(3)
                .auto_grow(true)
                .on_change(move |text, window, cx| write(Value::String(text.to_string()), window, cx))
        });
        area.update(cx, |area, cx| {
            if area.value() != value {
                area.set_value(value.clone(), window, cx);
            }
            area.set_validation(state, cx);
            area.set_disabled(disabled, cx);
        });
        area.into_any_element()
    } else {
        let obscured = node.str("variant") == Some("obscured");
        let size = match node.str("size") {
            Some("sm") => FieldSize::Sm,
            Some("lg") => FieldSize::Lg,
            _ => FieldSize::Md,
        };
        let field = view.widget(node, "field", window, cx, |window, cx| {
            let write = write.clone();
            let mut field = TextField::new(node.eid("field"), window, cx)
                .default_value(value.clone())
                .placeholder(placeholder.clone())
                .size(size)
                .mono(node.flag("mono"))
                .clearable(node.flag("clearable"))
                .on_change(move |text, window, cx| write(Value::String(text.to_string()), window, cx));
            if let Some(icon) = node.str("leading").and_then(icon_for) {
                field = field.leading(icon);
            }
            if obscured {
                field.input().update(cx, |input, cx| input.set_masked(true, window, cx));
            }
            field
        });
        field.update(cx, |field, cx| {
            if field.value() != value {
                field.set_value(value.clone(), window, cx);
            }
            field.set_validation(state, cx);
            field.set_disabled(disabled, cx);
        });
        field.into_any_element()
    };
    form_field(node, "label", control)
}

fn check_box(view: &mut A2uiSurface, node: &Node) -> AnyElement {
    let checked = crate::functions::to_bool(&view.value(node, "value"));
    let write = view.writer(node, "value");
    let mut check = Checkbox::new(node.eid("check"))
        .checked(checked)
        .on_change(move |state, window, cx| write(Value::Bool(*state == CheckedState::Checked), window, cx));
    if let Some(label) = node.opt_text("label") {
        check = check.label(label);
    }
    if let Some(description) = node.opt_text("description") {
        check = check.description(description);
    }
    check = check.disabled(node.flag("disabled"));
    let (_, message) = validation(node);
    match message {
        Some(message) => div()
            .flex()
            .flex_col()
            .gap(sp(4.))
            .child(check)
            .child(Text::new(message).size(TextSize::Sm))
            .into_any_element(),
        None => check.into_any_element(),
    }
}

fn choice_picker(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> AnyElement {
    let selected: Vec<String> = match view.value(node, "value") {
        Value::Array(items) => items.iter().map(crate::functions::to_text).collect(),
        Value::String(single) if !single.is_empty() => vec![single],
        _ => Vec::new(),
    };
    let options: Vec<(String, SharedString)> = node
        .get("options")
        .and_then(Value::as_array)
        .map(|options| {
            options
                .iter()
                .map(|option| {
                    (crate::functions::to_text(&option["value"]), crate::functions::to_text(&option["label"]).into())
                })
                .collect()
        })
        .unwrap_or_default();
    let filter = view.local(node, "filter").and_then(Value::as_str).unwrap_or_default().to_lowercase();
    let visible: Vec<(String, SharedString)> =
        options.into_iter().filter(|(_, label)| filter.is_empty() || label.to_lowercase().contains(&filter)).collect();
    let multiple = node.str("variant") == Some("multipleSelection");
    let write = view.writer(node, "value");
    let toggle = move |value: &str, selected: &[String]| -> Value {
        let mut next: Vec<String> = selected.to_vec();
        if multiple {
            match next.iter().position(|item| item == value) {
                Some(index) => {
                    next.remove(index);
                }
                None => next.push(value.to_owned()),
            }
        } else {
            next = vec![value.to_owned()];
        }
        Value::Array(next.into_iter().map(Value::String).collect())
    };
    let toggle = Rc::new(toggle);
    let control = if node.str("displayStyle") == Some("chips") {
        // Web: `ToggleButton size="sm"` in an `Inline gap={2} wrap` (ghost chips, the selected one sunken).
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(sp(OPTION_GAP))
            .children(visible.iter().map(|(value, label)| {
                let (write, toggle, selected_now) = (write.clone(), toggle.clone(), selected.clone());
                let value = value.clone();
                ToggleButton::new(node.eid(&format!("chip-{value}")), label.clone())
                    .size(Size::Sm)
                    .pressed(selected.contains(&value))
                    .on_pressed_change(move |_, window, cx| write(toggle(&value, &selected_now), window, cx))
            }))
            .into_any_element()
    } else if multiple {
        div()
            .flex()
            .flex_col()
            .gap(sp(OPTION_GAP))
            .children(visible.iter().map(|(value, label)| {
                let (write, toggle, selected_now) = (write.clone(), toggle.clone(), selected.clone());
                let value = value.clone();
                Checkbox::new(node.eid(&format!("option-{value}")))
                    .label(label.clone())
                    .checked(selected.contains(&value))
                    .on_change(move |_, window, cx| write(toggle(&value, &selected_now), window, cx))
            }))
            .into_any_element()
    } else {
        let write = write.clone();
        RadioGroup::new(node.eid("radios"))
            .value(selected.first().cloned())
            .children(
                visible.iter().map(|(value, label)| Radio::new(SharedString::from(value.clone())).label(label.clone())),
            )
            .on_change(move |value, window, cx| write(Value::Array(vec![Value::String(value.to_string())]), window, cx))
            .into_any_element()
    };
    let control = if node.flag("filterable") {
        let set_filter = view.set_local(node, "filter");
        let search = view.widget(node, "filter", window, cx, |window, cx| {
            TextField::new(node.eid("filter"), window, cx)
                .placeholder("Filter")
                .size(FieldSize::Sm)
                .leading(IconName::Search)
                .clearable(true)
                .on_change(move |text, window, cx| set_filter(Value::String(text.to_string()), window, cx))
        });
        div().flex().flex_col().gap(sp(OPTION_GAP)).child(search).child(control).into_any_element()
    } else {
        control
    };
    form_field(node, "label", control)
}

fn slider(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let min = node.number("min").unwrap_or(0.) as f32;
    let max = node.number("max").unwrap_or(100.).max(min as f64 + f64::EPSILON) as f32;
    let value = crate::functions::to_number(&view.value(node, "value")).unwrap_or(min as f64) as f32;
    let step = node.number("steps").filter(|steps| *steps >= 1.).map(|steps| (max - min) / steps as f32);
    let write = view.writer(node, "value");
    let label = node.opt_text("label");
    let widget = view.widget(node, "slider", window, cx, |_, cx| {
        let write = write.clone();
        let mut slider = Slider::new(cx)
            .min(min)
            .max(max)
            .value(vec![value])
            .show_value(node.bool("showValue").unwrap_or(true))
            .on_change(move |values, window, cx| {
                if let Some(value) = values.first() {
                    write(crate::functions::number(*value as f64), window, cx);
                }
            });
        if let Some(step) = step {
            slider = slider.step(step);
        }
        if node.str("tone") == Some("ai") {
            slider = slider.tone(SliderTone::Ai);
        }
        if let Some(label) = &label {
            slider = slider.aria_label(label.clone());
        }
        slider
    });
    let disabled = node.flag("disabled");
    widget.update(cx, |slider, cx| {
        if slider.values().first().is_none_or(|current| (current - value).abs() > f32::EPSILON) {
            slider.set_value(vec![value], cx);
        }
        slider.set_disabled(disabled, cx);
    });
    form_field(node, "label", widget.into_any_element())
}

fn date_time(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let value: SharedString = crate::functions::to_text(&view.value(node, "value")).into();
    let kind = MomentKind::of(node.flag("enableDate"), node.flag("enableTime"));
    // Web: the browser's date or time input, showing the locale's short form (`24.12.2026`, `12/24/2026, 02:30 PM`);
    // the data model keeps ISO 8601. A value that is no moment of the kind shows as written.
    let locale = DateLocale::system();
    let shown =
        move |value: &str| -> SharedString { locale.format(kind, value).unwrap_or_else(|| value.to_owned()).into() };
    let write = view.writer(node, "value");
    let this = view.this.clone();
    let field = view.widget(node, "field", window, cx, |window, cx| {
        // Its picker glyph after the text in the ink colour.
        let glyph = if kind == MomentKind::Time { IconName::Clock } else { IconName::Calendar };
        TextField::new(node.eid("field"), window, cx)
            .default_value(shown(&value))
            .placeholder(locale.placeholder(kind))
            .trailing(move |_, cx| Icon::new(glyph).size(sp(16.)).color(cx.theme().color.fg))
            .on_change(move |text, window, cx| {
                // The shown form or ISO goes in as ISO, an emptied field as ""; anything else stays in the field,
                // shown as an error (the redraw).
                match locale.parse(kind, text) {
                    Some(iso) => write(Value::String(iso), window, cx),
                    None if text.trim().is_empty() => write(Value::String(String::new()), window, cx),
                    None => {}
                }
                let _ = this.update(cx, |_, cx| cx.notify());
            })
    });
    // The data into the field when it changes, unless the field already holds that moment (as typed).
    let slot = (node.key.clone(), "shownValue".to_owned());
    let changed = view.local.get(&slot).and_then(Value::as_str) != Some(value.as_ref());
    if changed {
        view.local.insert(slot, Value::String(value.to_string()));
    }
    let (state, _) = validation(node);
    field.update(cx, |field, cx| {
        if changed && locale.parse(kind, &field.value()).as_deref() != Some(value.as_ref()) {
            field.set_value(shown(&value), window, cx);
        }
        let typed = field.value();
        let parses = typed.trim().is_empty() || locale.parse(kind, &typed).is_some();
        field.set_validation(if parses { state } else { Validation::Error }, cx);
    });
    form_field(node, "label", field.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::media_url;

    #[test]
    fn media_urls_follow_the_basic_catalog_rules() {
        assert_eq!(media_url(" https://example.com/a.png "), Some("https://example.com/a.png"));
        assert!(media_url("data:image/png;base64,AAA").is_some());
        assert!(media_url("/images/a.png").is_some());
        for rejected in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "https:host",
            "//evil.com/a",
            "\\\\evil.com",
            "ht\ttps://x",
            "",
        ] {
            assert!(media_url(rejected).is_none(), "{rejected}");
        }
    }
}
