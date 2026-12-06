//! HorizonUI catalog controls: Tray, IconButton, ButtonGroup, SegmentedControl, Link, FormField, TextArea,
//! NumberField, RadioGroup, Switch, Select, TagInput and FileDrop.
//!
//! Inputs write the user's edits back through two-way bindings. Entity controls (TextArea, NumberField, Select,
//! TagInput) are created once per instance and synced from the resolved value on each draw. Failing checks colour an
//! input's ring and show their first message under it; a `FormField` around the input adds its label and hint and
//! shows only its own `message`, so check messages never appear twice.

use horizon_core::sp;
use std::path::PathBuf;

use gpui::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, Window, div};
use horizon_actions::prelude::*;
use horizon_choice::prelude::*;
use horizon_core::prelude::*;
use horizon_fields::prelude::*;
use serde_json::{Map, Value, json};

use crate::functions::{to_bool, to_number, to_text};
use crate::render::{A2uiSurface, Node, icon_for};

pub fn render(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> Option<AnyElement> {
    let element = match node.component.as_str() {
        "Tray" => tray(view, node, window, cx),
        "IconButton" => icon_button(view, node),
        "ButtonGroup" => button_group(view, node, window, cx),
        "SegmentedControl" => segmented(view, node),
        "Link" => link(node),
        "FormField" => form_field(view, node, window, cx),
        "TextArea" => text_area(view, node, window, cx),
        "NumberField" => number_field(view, node, window, cx),
        "RadioGroup" => radio_group(view, node),
        "Switch" => switch(view, node),
        "Select" => select(view, node, window, cx),
        "TagInput" => tag_input(view, node, window, cx),
        "FileDrop" => file_drop(view, node),
        _ => return None,
    };
    Some(element)
}

fn size(node: &Node) -> Size {
    match node.str("size") {
        Some("sm") => Size::Sm,
        Some("lg") => Size::Lg,
        _ => Size::Md,
    }
}

fn field_size(node: &Node) -> FieldSize {
    match node.str("size") {
        Some("sm") => FieldSize::Sm,
        Some("lg") => FieldSize::Lg,
        _ => FieldSize::Md,
    }
}

/// Check failures as a field validation state and its first message.
fn validation(node: &Node) -> (Validation, Option<SharedString>) {
    if let Some(message) = node.resolved.messages().first() {
        return (Validation::Error, Some(message.clone().into()));
    }
    match node.resolved.notices().first() {
        Some(message) => (Validation::Warning, Some(message.clone().into())),
        None => (Validation::None, None),
    }
}

/// The control with its first check message under it (no wrapper while checks pass).
fn with_message(node: &Node, control: AnyElement) -> AnyElement {
    match validation(node) {
        (state, Some(message)) => FormField::new().validation(state).message(message).child(control).into_any_element(),
        _ => control,
    }
}

/// The objects of an array prop (`options`); anything else is skipped.
fn objects<'a>(node: &'a Node, key: &str) -> impl Iterator<Item = &'a Map<String, Value>> {
    node.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object)
}

fn field<'a>(item: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    item.get(key).and_then(Value::as_str).filter(|text| !text.is_empty())
}

fn flag(item: &Map<String, Value>, key: &str) -> bool {
    item.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// A string-list value (`["a", "b"]`); a lone string is one item.
fn strings(value: &Value) -> Vec<SharedString> {
    match value {
        Value::Array(items) => items.iter().map(to_text).filter(|text| !text.is_empty()).map(Into::into).collect(),
        Value::String(single) if !single.is_empty() => vec![single.clone().into()],
        _ => Vec::new(),
    }
}

fn tray(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let padding = if node.str("padding") == Some("sm") { TrayPadding::Sm } else { TrayPadding::Md };
    let radius = match node.str("radius") {
        Some("key") => TrayRadius::Key,
        Some("full") => TrayRadius::Full,
        _ => TrayRadius::Tray,
    };
    let children = view.slot(node, "children", window, cx);
    Tray::new().padding(padding).radius(radius).children(children).into_any_element()
}

fn icon_variant(node: &Node) -> ButtonVariant {
    match node.str("variant") {
        Some("secondary") => ButtonVariant::Secondary,
        Some("ai") => ButtonVariant::Ai,
        _ => ButtonVariant::Ghost,
    }
}

fn icon_button(view: &mut A2uiSurface, node: &Node) -> AnyElement {
    let label = node.text("label");
    let mut button =
        IconButton::new(node.eid("button"), node.str("icon").and_then(icon_for).unwrap_or(IconName::Circle))
            .label(label.clone())
            .variant(icon_variant(node))
            .size(size(node))
            .selected(node.flag("selected"))
            .loading(node.flag("loading"))
            .disabled(node.flag("disabled") || !node.resolved.is_valid());
    if let Some(action) = view.action(node, "onClick") {
        button = button.on_click(move |_, window, cx| action(window, cx));
    }
    if node.bool("tooltip") == Some(false) || label.is_empty() {
        return button.into_any_element();
    }
    Tooltip::new(node.eid("tooltip"), label).child(button).into_any_element()
}

/// A `Button` or `IconButton` child as a group button. HorizonUI's `ButtonGroup` takes `Button`s only, so an
/// `IconButton` becomes an icon-only `Button` (same variant, icon and accessible name; no tooltip, as attached
/// segments sit flush).
fn group_button(view: &A2uiSurface, node: &Node) -> Option<Button> {
    let disabled = node.flag("disabled") || !node.resolved.is_valid();
    let (mut button, action) = match node.component.as_str() {
        "Button" => {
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
            let mut button = Button::new(node.eid("button"), label).variant(variant);
            if let Some(icon) = node.str("leading").and_then(icon_for).or_else(|| child.and_then(Node::icon)) {
                button = button.leading(icon);
            }
            (button, view.action(node, "action"))
        }
        "IconButton" => {
            let button = Button::new(node.eid("button"), SharedString::default())
                .variant(icon_variant(node))
                .leading(node.str("icon").and_then(icon_for).unwrap_or(IconName::Circle))
                .aria_label(node.text("label"));
            (button, view.action(node, "onClick"))
        }
        _ => return None,
    };
    button = button.disabled(disabled).loading(node.flag("loading")).selected(node.flag("selected"));
    if let Some(action) = action {
        button = button.on_click(move |_, window, cx| action(window, cx));
    }
    Some(button)
}

fn button_group(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    if node.flag("attached") {
        let buttons: Option<Vec<Button>> =
            node.slot("children").iter().map(|child| group_button(view, child)).collect();
        if let Some(buttons) = buttons {
            // One size per attached group keeps the seams exact; the first button's size sets it.
            let size = node.first("children").map_or(Size::Md, size);
            return ButtonGroup::new(node.eid("group")).attached(true).size(size).children(buttons).into_any_element();
        }
    }
    // Detached, or holding a child that is not a button: ButtonGroup's detached row (8px gap) of the children as
    // they draw on their own, tooltips and per-button sizes included.
    let children = view.slot(node, "children", window, cx);
    div().flex().flex_none().items_center().gap(sp(8.)).children(children).into_any_element()
}

fn segmented(view: &mut A2uiSurface, node: &Node) -> AnyElement {
    let options: Vec<SegmentedOption> = objects(node, "options")
        .filter_map(|item| {
            let value = field(item, "value")?;
            let mut option = SegmentedOption::new(value.to_owned(), field(item, "label").unwrap_or(value).to_owned())
                .disabled(flag(item, "disabled"));
            if let Some(icon) = field(item, "icon").and_then(icon_for) {
                option = option.icon(icon);
            }
            Some(option)
        })
        .collect();
    let value = to_text(&view.value(node, "value"));
    let write = view.writer(node, "value");
    let mut control = SegmentedControl::new(node.eid("segmented"), options)
        .size(size(node))
        .disabled(node.flag("disabled"))
        .on_value_change(move |value, window, cx| write(Value::String(value.to_string()), window, cx));
    if !value.is_empty() {
        control = control.value(value);
    }
    if let Some(label) = node.resolved.a11y.label.clone() {
        control = control.aria_label(label);
    }
    with_message(node, control.into_any_element())
}

fn link(node: &Node) -> AnyElement {
    // `href` goes through the http/https/mailto allowlist; other URLs draw an inert link.
    Link::new(node.eid("link"), node.text("label"))
        .href(node.text("href"))
        .external(node.flag("external"))
        .muted(node.flag("muted"))
        .into_any_element()
}

fn form_field(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let child = node.first("child").cloned();
    // The agent's `validation` wins; without it the child's failing checks colour the field's own message. The
    // child draws its check messages itself, so they are not repeated here.
    let state = match node.str("validation") {
        Some("error") => Validation::Error,
        Some("warning") => Validation::Warning,
        Some("success") => Validation::Success,
        Some(_) => Validation::None,
        None => child.as_ref().map_or(Validation::None, |child| validation(child).0),
    };
    let mut field = FormField::new().validation(state).required(node.flag("required"));
    if node.str("orientation") == Some("horizontal") {
        field = field.horizontal();
    }
    if let Some(label) = node.opt_text("label") {
        field = field.label(label);
    }
    if let Some(hint) = node.opt_text("hint") {
        field = field.hint(hint);
    }
    if let Some(message) = node.opt_text("message") {
        field = field.message(message);
    }
    match child {
        Some(child) => field.child(view.child(&child, window, cx)).into_any_element(),
        None => field.into_any_element(),
    }
}

fn text_area(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let value: SharedString = to_text(&view.value(node, "value")).into();
    let (state, _) = validation(node);
    let disabled = node.flag("disabled");
    let write = view.writer(node, "value");
    let min_rows = node.number("minRows").filter(|rows| *rows >= 1.).unwrap_or(3.) as usize;
    let max_rows = (node.number("maxRows").filter(|rows| *rows >= 1.).unwrap_or(12.) as usize).max(min_rows);
    let area = view.widget(node, "area", window, cx, |window, cx| {
        TextArea::new(node.eid("area"), window, cx)
            .default_value(value.clone())
            .placeholder(node.text("placeholder"))
            .min_rows(min_rows)
            .max_rows(max_rows)
            .auto_grow(node.bool("autoGrow").unwrap_or(true))
            .mono(node.flag("mono"))
            .on_change(move |text, window, cx| write(Value::String(text.to_string()), window, cx))
    });
    area.update(cx, |area, cx| {
        if area.value() != value {
            area.set_value(value.clone(), window, cx);
        }
        area.set_validation(state, cx);
        area.set_disabled(disabled, cx);
    });
    with_message(node, area.into_any_element())
}

fn number_field(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let min = node.number("min").unwrap_or(0.);
    let max = node.number("max").unwrap_or(100.).max(min);
    let step = node.number("step").filter(|step| *step > 0.).unwrap_or(1.);
    let value = to_number(&view.value(node, "value")).unwrap_or(min);
    let (state, _) = validation(node);
    let disabled = node.flag("disabled");
    let write = view.writer(node, "value");
    // `mono`: NumberField always draws its digits in the field's tabular sans; there is no mono switch.
    let number = view.widget(node, "number", window, cx, |window, cx| {
        let mut number = NumberField::new(node.eid("number"), window, cx)
            .min(min)
            .max(max)
            .step(step)
            .default_value(value)
            .size(field_size(node))
            .on_change(move |value, window, cx| write(crate::functions::number(value), window, cx));
        if let Some(unit) = node.opt_text("unit") {
            number = number.unit(unit);
        }
        number
    });
    number.update(cx, |number, cx| {
        if (number.value() - value.clamp(min, max)).abs() > f64::EPSILON {
            number.set_value(value, window, cx);
        }
        number.set_validation(state, cx);
        number.set_disabled(disabled, cx);
    });
    with_message(node, number.into_any_element())
}

fn radio_group(view: &mut A2uiSurface, node: &Node) -> AnyElement {
    let radios: Vec<Radio> = objects(node, "options")
        .filter_map(|item| {
            let value = field(item, "value")?;
            let mut radio = Radio::new(value.to_owned())
                .label(field(item, "label").unwrap_or(value).to_owned())
                .disabled(flag(item, "disabled"));
            if let Some(description) = field(item, "description") {
                radio = radio.description(description.to_owned());
            }
            Some(radio)
        })
        .collect();
    let value = to_text(&view.value(node, "value"));
    let write = view.writer(node, "value");
    let orientation =
        if node.str("orientation") == Some("horizontal") { Orientation::Horizontal } else { Orientation::Vertical };
    let mut group = RadioGroup::new(node.eid("radios"))
        .value(Some(value).filter(|value| !value.is_empty()))
        .orientation(orientation)
        .disabled(node.flag("disabled"))
        .children(radios)
        .on_change(move |value, window, cx| write(Value::String(value.to_string()), window, cx));
    if let Some(label) = node.resolved.a11y.label.clone() {
        group = group.aria_label(label);
    }
    with_message(node, group.into_any_element())
}

fn switch(view: &mut A2uiSurface, node: &Node) -> AnyElement {
    let checked = to_bool(&view.value(node, "checked"));
    let write = view.writer(node, "checked");
    let mut switch = Switch::new(node.eid("switch"))
        .checked(checked)
        .size(if node.str("size") == Some("sm") { Size::Sm } else { Size::Md })
        .disabled(node.flag("disabled"))
        .on_change(move |on, window, cx| write(Value::Bool(*on), window, cx));
    if let Some(label) = node.opt_text("label") {
        switch = switch.label(label);
    }
    with_message(node, switch.into_any_element())
}

fn select_options(node: &Node) -> Vec<SelectOption> {
    objects(node, "options")
        .filter_map(|item| {
            let value = field(item, "value")?;
            let mut option = SelectOption::new(value.to_owned(), field(item, "label").unwrap_or(value).to_owned())
                .disabled(flag(item, "disabled"));
            if let Some(icon) = field(item, "icon").and_then(icon_for) {
                option = option.icon(icon);
            }
            if let Some(description) = field(item, "description") {
                option = option.description(description.to_owned());
            }
            if let Some(group) = field(item, "group") {
                option = option.group(group.to_owned());
            }
            Some(option)
        })
        .collect()
}

fn select(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let options = select_options(node);
    let value = Some(to_text(&view.value(node, "value"))).filter(|value| !value.is_empty()).map(SharedString::from);
    let (state, _) = validation(node);
    let disabled = node.flag("disabled");
    let write = view.writer(node, "value");
    // `required`: Select has no required mark of its own; a FormField around it shows one (`FormField.required`).
    let widget = view.widget(node, "select", window, cx, |_, cx| {
        let mut select = Select::new(node.eid("select"), cx)
            .options(options.clone())
            .size(field_size(node))
            .on_change(move |value, window, cx| write(Value::String(value.to_string()), window, cx));
        if let Some(placeholder) = node.opt_text("placeholder") {
            select = select.placeholder(placeholder);
        }
        if let Some(value) = &value {
            select = select.default_value(value.clone());
        }
        select
    });
    // The options the widget holds, kept beside it: replaced only when the agent sends different ones (each
    // replacement notifies the select, which would redraw the surface).
    let shown = view.widget(node, "select-options", window, cx, |_, _| options.clone());
    let changed = shown.read(cx) != &options;
    if changed {
        shown.update(cx, |shown, _| *shown = options.clone());
    }
    widget.update(cx, |select, cx| {
        if changed {
            select.set_options(options, cx);
        }
        select.set_value(value, cx);
        select.set_validation(state, cx);
        select.set_disabled(disabled, window, cx);
    });
    with_message(node, widget.into_any_element())
}

fn tag_input(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let tags = strings(&view.value(node, "value"));
    let (state, _) = validation(node);
    let disabled = node.flag("disabled");
    let write = view.writer(node, "value");
    // `suggestions`, `placeholder` and `max` are read when the widget is created (TagInput has no setters for them);
    // `required` has no mark of its own: a FormField around it shows one.
    let widget = view.widget(node, "tags", window, cx, |window, cx| {
        let mut input = TagInput::new(node.eid("tags"), window, cx)
            .default_value(tags.clone())
            .suggestions(node.get("suggestions").map(strings).unwrap_or_default())
            .on_change(move |tags, window, cx| {
                write(Value::Array(tags.iter().map(|tag| Value::String(tag.to_string())).collect()), window, cx)
            });
        if let Some(placeholder) = node.opt_text("placeholder") {
            input = input.placeholder(placeholder);
        }
        if let Some(max) = node.number("max").filter(|max| *max >= 1.) {
            input = input.max(max as usize);
        }
        input
    });
    widget.update(cx, |input, cx| {
        input.set_value(tags, window, cx);
        input.set_validation(state, cx);
        input.set_disabled(disabled, window, cx);
    });
    with_message(node, widget.into_any_element())
}

/// A file's MIME type from its extension (what a browser reports for common files; empty when unknown).
fn mime(path: &std::path::Path) -> &'static str {
    let extension = path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "zip" => "application/zip",
        "csv" => "text/csv",
        "md" => "text/markdown",
        "html" | "htm" => "text/html",
        "txt" | "log" => "text/plain",
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        _ => "",
    }
}

fn file_drop(view: &mut A2uiSurface, node: &Node) -> AnyElement {
    let status = match node.str("status") {
        Some("dragging") => FileDropStatus::Dragging,
        Some("uploading") => FileDropStatus::Uploading,
        Some("done") => FileDropStatus::Done,
        Some("error") => FileDropStatus::Error,
        _ => FileDropStatus::Idle,
    };
    let mut drop = FileDrop::new(node.eid("drop"))
        .multiple(node.flag("multiple"))
        .status(status)
        .progress(node.number("progress").unwrap_or(0.).clamp(0., 100.) as f32)
        .disabled(node.flag("disabled"));
    if let Some(title) = node.opt_text("title") {
        drop = drop.title(title);
    }
    if let Some(hint) = node.opt_text("hint") {
        drop = drop.hint(hint);
    }
    // `accept`: extensions only (`.png,.jpg`); GPUI hands over paths, so MIME patterns are not enforced.
    if let Some(accept) = node.str("accept") {
        drop = drop.accept(accept);
    }
    if let Some(on_files) = view.action_with(node, "onFiles") {
        drop = drop.on_files(move |paths: &[PathBuf], window, cx| {
            let files: Vec<Value> = paths
                .iter()
                .map(|path| {
                    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                    let size = std::fs::metadata(path).map_or(0, |meta| meta.len());
                    json!({ "name": name, "size": size, "type": mime(path) })
                })
                .collect();
            on_files(json!({ "files": files }), window, cx);
        });
    }
    with_message(node, drop.into_any_element())
}
