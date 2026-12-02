//! HorizonUI catalog renderers for data, feedback and navigation: Badge, Tag, ResourceChip, Avatar, AvatarStack,
//! StatusPill, DeltaPill, Stat, Sparkline, PropertyGrid, Timeline, Tree, ResourceTable, DataGrid, Banner, InlineAlert,
//! ProgressBar, ProgressSteps, EmptyState, ErrorCard, Accordion and Stepper.
//!
//! List and object props (rows, columns, nodes, steps, people) arrive resolved; fields that are missing or of the
//! wrong type are skipped. Stateful widgets (Tree, DataGrid, ResourceTable, PropertyGrid) are created once per
//! instance and re-fed only when their data changes, so a redraw of the surface never notifies them.

use std::sync::Arc;

use gpui::{AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Window};
use horizon_core::prelude::*;
use horizon_data::prelude::*;
use horizon_feedback::prelude::*;
use horizon_navigation::prelude::*;
use horizon_tables::prelude::*;
use serde_json::{Map, Value, json};

use crate::functions::{to_bool, to_number, to_text};
use crate::render::basic::media_url;
use crate::render::{A2uiSurface, Node, icon_for};

pub fn render(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> Option<AnyElement> {
    let element = match node.component.as_str() {
        "Badge" => badge(node),
        "Tag" => tag(view, node),
        "ResourceChip" => resource_chip(view, node),
        "Avatar" => avatar(node),
        "AvatarStack" => avatar_stack(node),
        "StatusPill" => status_pill(node),
        "DeltaPill" => delta_pill(node),
        "Stat" => stat(node),
        "Sparkline" => sparkline(node),
        "PropertyGrid" => property_grid(view, node, window, cx),
        "Timeline" => timeline(node),
        "Tree" => tree(view, node, window, cx),
        "ResourceTable" => resource_table(view, node, window, cx),
        "DataGrid" => data_grid(view, node, window, cx),
        "Banner" => banner(view, node, window, cx),
        "InlineAlert" => inline_alert(node),
        "ProgressBar" => progress_bar(node),
        "ProgressSteps" => progress_steps(node),
        "EmptyState" => empty_state(view, node, window, cx),
        "ErrorCard" => error_card(view, node),
        "Accordion" => accordion(view, node, window, cx),
        "Stepper" => stepper(view, node, window, cx),
        _ => return None,
    };
    Some(element)
}

// Value parsing.

/// The objects of a list prop (non-objects skipped).
fn objects(value: Option<&Value>) -> impl Iterator<Item = &Map<String, Value>> {
    value.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object)
}

/// A non-empty text field of an item.
fn field(item: &Map<String, Value>, key: &str) -> Option<SharedString> {
    item.get(key).map(to_text).filter(|text| !text.is_empty()).map(Into::into)
}

fn flag(item: &Map<String, Value>, key: &str) -> bool {
    item.get(key).is_some_and(to_bool)
}

fn item_icon(item: &Map<String, Value>) -> Option<IconName> {
    item.get("icon").and_then(Value::as_str).and_then(icon_for)
}

/// A string list (`DynamicStringList`), non-strings coerced to text.
fn strings(value: &Value) -> Vec<SharedString> {
    value.as_array().into_iter().flatten().map(|item| SharedString::from(to_text(item))).collect()
}

fn string_list(ids: &[SharedString]) -> Value {
    Value::Array(ids.iter().map(|id| Value::String(id.to_string())).collect())
}

/// A number series (`spark`, `data`).
fn series(value: Option<&Value>) -> Arc<[f32]> {
    value.and_then(Value::as_array).into_iter().flatten().filter_map(to_number).map(|n| n as f32).collect()
}

fn tone(value: Option<&str>) -> Option<Tone> {
    Some(match value? {
        "accent" => Tone::Accent,
        "danger" => Tone::Danger,
        "ai" => Tone::Ai,
        "warning" => Tone::Warning,
        "success" => Tone::Success,
        "neutral" => Tone::Neutral,
        "info" => Tone::Info,
        _ => return None,
    })
}

fn cat(value: Option<&str>) -> Option<CatColor> {
    Some(match value? {
        "cat-1" => CatColor::Cat1,
        "cat-2" => CatColor::Cat2,
        "cat-3" => CatColor::Cat3,
        "cat-4" => CatColor::Cat4,
        "cat-5" => CatColor::Cat5,
        "cat-6" => CatColor::Cat6,
        "cat-7" => CatColor::Cat7,
        "cat-8" => CatColor::Cat8,
        _ => return None,
    })
}

fn avatar_size(value: Option<f64>) -> AvatarSize {
    match value.map(|size| size.round() as i64) {
        Some(16) => AvatarSize::S16,
        Some(20) => AvatarSize::S20,
        Some(32) => AvatarSize::S32,
        Some(40) => AvatarSize::S40,
        _ => AvatarSize::S24,
    }
}

fn file_kind(value: &str) -> Option<FileKind> {
    Some(match value {
        "md" => FileKind::Md,
        "folder" => FileKind::Folder,
        "folder-open" => FileKind::FolderOpen,
        "module" => FileKind::Module,
        "source-folder" => FileKind::SourceFolder,
        "test-folder" => FileKind::TestFolder,
        "resources" => FileKind::Resources,
        "ts" => FileKind::Ts,
        "tsx" => FileKind::Tsx,
        "js" => FileKind::Js,
        "jsx" => FileKind::Jsx,
        "json" => FileKind::Json,
        "css" => FileKind::Css,
        "html" => FileKind::Html,
        "kotlin" => FileKind::Kotlin,
        "java" => FileKind::Java,
        "go" => FileKind::Go,
        "rust" => FileKind::Rust,
        "python" => FileKind::Python,
        "swift" => FileKind::Swift,
        "yaml" => FileKind::Yaml,
        "toml" => FileKind::Toml,
        "xml" => FileKind::Xml,
        "sql" => FileKind::Sql,
        "shell" => FileKind::Shell,
        "docker" => FileKind::Docker,
        "git" => FileKind::Git,
        "lock" => FileKind::Lock,
        "image" => FileKind::Image,
        "env" => FileKind::Env,
        "config" => FileKind::Config,
        "file" => FileKind::File,
        _ => return None,
    })
}

/// The last data a stateful widget was fed, so it is re-fed (and redrawn) only when that data changes.
struct Seen(Value);

/// Whether `value` differs from what was recorded under `kind` (recording it). The first call records and reports no
/// change: the widget was just created from the same value.
fn changed(
    view: &mut A2uiSurface,
    node: &Node,
    kind: &'static str,
    value: &Value,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> bool {
    let seen = view.widget(node, kind, window, cx, |_, _| Seen(value.clone()));
    seen.update(cx, |seen, _| {
        let changed = seen.0 != *value;
        if changed {
            seen.0 = value.clone();
        }
        changed
    })
}

/// A widget entity that is rebuilt when its data changes (for widgets without data setters).
struct Rebuilt<T>(Entity<T>);

// Small display components.

fn badge(node: &Node) -> AnyElement {
    let variant = match node.str("variant") {
        Some("solid") => BadgeVariant::Solid,
        Some("outline") => BadgeVariant::Outline,
        _ => BadgeVariant::Soft,
    };
    let size = if node.str("size") == Some("sm") { BadgeSize::Sm } else { BadgeSize::Md };
    let mut badge =
        Badge::new(node.text("label")).tone(tone(node.str("tone")).unwrap_or(Tone::Accent)).variant(variant).size(size);
    if let Some(icon) = node.str("icon").and_then(icon_for) {
        badge = badge.icon(icon);
    }
    badge.into_any_element()
}

fn tag(view: &A2uiSurface, node: &Node) -> AnyElement {
    let mut tag = Tag::new(node.text("label")).id(node.eid("tag"));
    if let Some(color) = cat(node.str("color")) {
        tag = tag.cat(color);
    }
    if let Some(icon) = node.str("icon").and_then(icon_for) {
        tag = tag.icon(icon);
    }
    if let Some(remove) = view.action(node, "onRemove") {
        tag = tag.on_remove(move |_, window, cx| remove(window, cx));
    }
    tag.into_any_element()
}

fn resource_chip(view: &A2uiSurface, node: &Node) -> AnyElement {
    let mut chip = ResourceChip::new(node.eid("chip"), node.text("name"))
        .color(cat(node.str("color")).unwrap_or(CatColor::Cat2))
        .disabled(node.flag("disabled"));
    if let Some(monogram) = node.opt_text("monogram") {
        chip = chip.monogram(monogram);
    }
    if let Some(src) = node.str("avatarUrl").and_then(media_url) {
        chip = chip.avatar(SharedString::from(src.to_owned()));
    }
    if let Some(click) = view.action(node, "onClick") {
        chip = chip.on_click(move |_, window, cx| click(window, cx));
    }
    chip.into_any_element()
}

fn avatar(node: &Node) -> AnyElement {
    let mut avatar = Avatar::new(node.text("name")).size(avatar_size(node.number("size"))).bot(node.flag("bot"));
    if let Some(src) = node.str("src").and_then(media_url) {
        avatar = avatar.src(SharedString::from(src.to_owned()));
    }
    let presence = match node.str("status") {
        Some("online") => Some(Presence::Online),
        Some("busy") => Some(Presence::Busy),
        Some("away") => Some(Presence::Away),
        Some("offline") => Some(Presence::Offline),
        _ => None,
    };
    if let Some(presence) = presence {
        avatar = avatar.presence(presence);
    }
    avatar.into_any_element()
}

fn avatar_stack(node: &Node) -> AnyElement {
    let people: Vec<Person> = objects(node.get("people"))
        .filter_map(|item| {
            let person = Person::new(field(item, "name")?);
            Some(match item.get("src").and_then(Value::as_str).and_then(media_url) {
                Some(src) => person.src(SharedString::from(src.to_owned())),
                None => person,
            })
        })
        .collect();
    let max = node.number("max").filter(|max| *max >= 0.).map_or(3, |max| max as usize);
    AvatarStack::new(people).max(max).size(avatar_size(node.number("size"))).into_any_element()
}

fn status_pill(node: &Node) -> AnyElement {
    let status = match node.str("status") {
        Some("ai") => PillStatus::Ai,
        Some("error") => PillStatus::Error,
        Some("warning") => PillStatus::Warning,
        Some("syncing") => PillStatus::Syncing,
        Some("ok") => PillStatus::Ok,
        _ => PillStatus::Idle,
    };
    let label = node.opt_text("label").unwrap_or_else(|| node.text("status"));
    let mut pill = StatusPill::new(status, label).id(node.eid("pill"));
    if let Some(detail) = node.opt_text("detail") {
        pill = pill.detail(detail);
    }
    pill.into_any_element()
}

fn delta_pill(node: &Node) -> AnyElement {
    // `delta` is in percent, as DeltaPill takes it.
    let mut pill = DeltaPill::new(node.number("delta").unwrap_or(0.)).value(node.text("value"));
    if let Some(tone) = tone(node.str("tone")) {
        pill = pill.tone(tone);
    }
    pill.into_any_element()
}

fn stat(node: &Node) -> AnyElement {
    let mut stat = Stat::new(node.text("label"), node.text("value"));
    // `delta` is in percent, as Stat takes it.
    if let Some(delta) = node.number("delta") {
        stat = stat.delta(delta);
    }
    if let Some(unit) = node.opt_text("unit") {
        stat = stat.unit(unit);
    }
    let spark = series(node.get("spark"));
    if !spark.is_empty() {
        stat = stat.spark(spark);
    }
    if let Some(tone) = tone(node.str("tone")) {
        stat = stat.tone(tone);
    }
    if let Some(icon) = node.str("icon").and_then(icon_for) {
        stat = stat.icon(icon);
    }
    stat.into_any_element()
}

fn sparkline(node: &Node) -> AnyElement {
    Sparkline::new(series(node.get("data")))
        .id(node.eid("spark"))
        .height(node.number("height").filter(|height| *height > 0.).unwrap_or(32.) as f32)
        .tone(tone(node.str("tone")).unwrap_or(Tone::Accent))
        .area(node.bool("area").unwrap_or(true))
        .animate(node.bool("animate").unwrap_or(true))
        .into_any_element()
}

// Tables.

fn property_rows(value: Option<&Value>) -> Vec<PropertyRow> {
    objects(value)
        .filter_map(|item| {
            let row = PropertyRow::new(field(item, "key")?, field(item, "value").unwrap_or_default())
                .mono(flag(item, "mono"));
            Some(match field(item, "group") {
                Some(group) => row.group(group),
                None => row,
            })
        })
        .collect()
}

fn property_grid(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> AnyElement {
    let collapsible = node.flag("collapsibleGroups");
    let build = |window: &mut Window, cx: &mut gpui::App| {
        let rows = property_rows(node.get("rows"));
        let id = node.eid("props");
        cx.new(|cx| PropertyGrid::new(id, rows, window, cx).collapsible_groups(collapsible))
    };
    let holder = view.widget(node, "props", window, cx, |window, cx| Rebuilt(build(window, cx)));
    // PropertyGrid takes its rows at construction only: new data builds a new grid.
    let data = json!([node.get("rows"), collapsible]);
    if changed(view, node, "props-data", &data, window, cx) {
        let grid = build(window, cx);
        holder.update(cx, |holder, _| holder.0 = grid);
    }
    holder.read(cx).0.clone().into_any_element()
}

fn timeline(node: &Node) -> AnyElement {
    let items = objects(node.get("items")).filter_map(|item| {
        let mut entry = TimelineItem::new(field(item, "id")?, field(item, "title")?);
        if let Some(time) = field(item, "time") {
            entry = entry.time(time);
        }
        if let Some(description) = field(item, "description") {
            entry = entry.description(description);
        }
        let status = match item.get("status").and_then(Value::as_str) {
            Some("error") => Some(TimelineStatus::Error),
            Some("done") => Some(TimelineStatus::Done),
            Some("active") => Some(TimelineStatus::Active),
            Some("pending") => Some(TimelineStatus::Pending),
            _ => None,
        };
        if let Some(status) = status {
            entry = entry.status(status);
        }
        if let Some(icon) = item_icon(item) {
            entry = entry.icon(icon);
        }
        Some(entry)
    });
    Timeline::new(node.key.clone(), items.collect::<Vec<_>>()).into_any_element()
}

fn tree_node(item: &Map<String, Value>, depth: usize) -> Option<TreeNode> {
    let mut node = TreeNode::new(field(item, "id")?, field(item, "label")?).disabled(flag(item, "disabled"));
    if let Some(kind) = item.get("kind").and_then(Value::as_str).and_then(file_kind) {
        node = node.kind(kind);
    }
    if let Some(icon) = item_icon(item) {
        node = node.icon(icon);
    }
    let status = match item.get("status").and_then(Value::as_str) {
        Some("modified") => VcsStatus::Modified,
        Some("added") => VcsStatus::Added,
        Some("deleted") => VcsStatus::Deleted,
        Some("conflict") => VcsStatus::Conflict,
        Some("ignored") => VcsStatus::Ignored,
        _ => VcsStatus::None,
    };
    node = node.status(status);
    if let Some(meta) = field(item, "meta") {
        node = node.meta(meta);
    }
    if let Some(badge) = field(item, "badge") {
        node = node.badge(badge);
    }
    // Deeper levels than any real tree are dropped rather than recursed into.
    if depth < 64 {
        node = node.children(
            objects(item.get("children")).filter_map(|child| tree_node(child, depth + 1)).collect::<Vec<_>>(),
        );
    }
    Some(node)
}

fn tree_nodes(value: Option<&Value>) -> Vec<TreeNode> {
    objects(value).filter_map(|item| tree_node(item, 0)).collect()
}

fn tree(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let selected = Some(to_text(&view.value(node, "selected"))).filter(|id| !id.is_empty()).map(SharedString::from);
    let expanded = view.value(node, "expanded");
    let select = view.writer(node, "selected");
    let expand = view.writer(node, "expanded");
    let activate = view.action_with(node, "onActivate");
    let widget = view.widget(node, "tree", window, cx, |_, cx| {
        let mut tree = Tree::new(node.eid("tree"), tree_nodes(node.get("nodes")), cx)
            .default_expanded(strings(&expanded))
            .indent_guides(node.bool("indentGuides").unwrap_or(true))
            .on_select(move |id, window, cx| select(Value::String(id.to_string()), window, cx))
            .on_expanded_change(move |ids, window, cx| expand(string_list(ids), window, cx));
        if let Some(id) = &selected {
            tree = tree.default_selected(id.clone());
        }
        if let Some(activate) = activate {
            tree = tree.on_activate(move |id, window, cx| activate(json!({ "nodeId": id.to_string() }), window, cx));
        }
        tree
    });
    // indentGuides is applied when the tree is created (Tree has no setter for it).
    let nodes = node.get("nodes").cloned().unwrap_or(Value::Null);
    let nodes_changed = changed(view, node, "tree-nodes", &nodes, window, cx);
    let expanded_changed = changed(view, node, "tree-expanded", &expanded, window, cx);
    widget.update(cx, |tree, cx| {
        if nodes_changed {
            tree.set_nodes(tree_nodes(Some(&nodes)), cx);
        }
        if expanded_changed {
            tree.set_expanded(strings(&expanded), cx);
        }
        if tree.selected() != selected.as_ref() {
            tree.set_selected(selected, cx);
        }
    });
    widget.into_any_element()
}

fn resource_rows(value: Option<&Value>) -> Vec<ResourceRow> {
    objects(value)
        .filter_map(|item| {
            let status = match item.get("status").and_then(Value::as_str) {
                Some("error") => ResourceStatus::Error,
                Some("warning") => ResourceStatus::Warning,
                Some("syncing") => ResourceStatus::Syncing,
                _ => ResourceStatus::Ok,
            };
            let row = ResourceRow::new(
                field(item, "id")?,
                field(item, "name")?,
                field(item, "type").unwrap_or_default(),
                status,
                field(item, "updated").unwrap_or_default(),
            );
            Some(match field(item, "size") {
                Some(size) => row.size(size),
                None => row,
            })
        })
        .collect()
}

fn resource_table(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> AnyElement {
    let widget = view.widget(node, "resources", window, cx, |_, cx| {
        ResourceTable::new(node.eid("resources"), resource_rows(node.get("rows"))).build(cx)
    });
    let rows = node.get("rows").cloned().unwrap_or(Value::Null);
    if changed(view, node, "resources-rows", &rows, window, cx) {
        widget.update(cx, |grid, cx| grid.set_rows(resource_rows(Some(&rows)), cx));
    }
    widget.into_any_element()
}

/// A DataGrid row: its id and its column values.
struct JsonRow {
    id: SharedString,
    cells: Map<String, Value>,
}

impl GridRow for JsonRow {
    fn id(&self) -> SharedString {
        self.id.clone()
    }
}

fn grid_rows(value: Option<&Value>) -> Vec<JsonRow> {
    objects(value)
        .enumerate()
        .map(|(index, cells)| JsonRow {
            id: field(cells, "id").unwrap_or_else(|| index.to_string().into()),
            cells: cells.clone(),
        })
        .collect()
}

fn grid_columns(value: Option<&Value>) -> Vec<Column<JsonRow>> {
    objects(value)
        .filter_map(|item| {
            let key = field(item, "key")?;
            let header = field(item, "header").unwrap_or_default();
            let accessor_key = key.clone();
            let mut column =
                Column::new(key, header, move |row: &JsonRow| match row.cells.get(accessor_key.as_ref()) {
                    Some(Value::Number(number)) => CellValue::Number(number.as_f64().unwrap_or(0.)),
                    Some(value) => CellValue::Text(to_text(value).into()),
                    None => CellValue::Text(SharedString::default()),
                })
                .sortable(flag(item, "sortable"))
                .mono(flag(item, "mono"));
            if let Some(width) = item.get("width").and_then(to_number).filter(|width| *width > 0.) {
                column = column.width(width as f32);
            }
            if let Some(min_width) = item.get("minWidth").and_then(to_number).filter(|width| *width > 0.) {
                column = column.min_width(min_width as f32);
            }
            column = column.align(match item.get("align").and_then(Value::as_str) {
                Some("right") => ColumnAlign::Right,
                Some("center") => ColumnAlign::Center,
                _ => ColumnAlign::Left,
            });
            Some(column)
        })
        .collect()
}

fn data_grid(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let selected = view.value(node, "selected");
    let loading = node.flag("loading");
    let select = view.writer(node, "selected");
    let activate = view.action_with(node, "onRowActivate");
    // `sort` is the initial sort, `selectable`, `resizableColumns`, `density` and `maxHeight` are applied when the
    // grid is created (DataGrid has no setters for them). `stickyHeader`: the GPUI grid's header always stays put
    // above its scrolling body.
    let widget = view.widget(node, "grid", window, cx, |_, cx| {
        let sort = node.get("sort").and_then(Value::as_object).and_then(|sort| {
            let dir =
                if sort.get("dir").and_then(Value::as_str) == Some("desc") { SortDir::Desc } else { SortDir::Asc };
            Some(Sort::new(field(sort, "key")?, dir))
        });
        let density =
            if node.str("density") == Some("compact") { GridDensity::Compact } else { GridDensity::Comfortable };
        let mut grid =
            DataGrid::new(node.eid("grid"), grid_columns(node.get("columns")), grid_rows(node.get("rows")), cx)
                .default_sort(sort)
                .default_selected(strings(&selected))
                .selectable(node.flag("selectable"))
                .resizable_columns(node.flag("resizableColumns"))
                .density(density)
                .loading(loading)
                .on_selected_change(move |ids, window, cx| select(string_list(ids), window, cx));
        if let Some(max_height) = node.number("maxHeight").filter(|height| *height > 0.) {
            grid = grid.max_height(max_height as f32);
        }
        if let Some(activate) = activate {
            grid = grid.on_row_activate(move |id, window, cx| activate(json!({ "rowId": id.to_string() }), window, cx));
        }
        grid
    });
    let columns = node.get("columns").cloned().unwrap_or(Value::Null);
    let rows = node.get("rows").cloned().unwrap_or(Value::Null);
    let columns_changed = changed(view, node, "grid-columns", &columns, window, cx);
    let rows_changed = changed(view, node, "grid-rows", &rows, window, cx);
    let selected_changed = changed(view, node, "grid-selected", &selected, window, cx);
    widget.update(cx, |grid, cx| {
        if columns_changed {
            grid.set_columns(grid_columns(Some(&columns)), cx);
        }
        if rows_changed {
            grid.set_rows(grid_rows(Some(&rows)), cx);
        }
        if selected_changed {
            grid.set_selected(strings(&selected), cx);
        }
        grid.set_loading(loading, cx);
    });
    widget.into_any_element()
}

// Feedback.

fn banner(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    // The GPUI Banner always has its close button; without onDismiss it only hides the banner locally.
    let mut banner = Banner::new(node.eid("banner")).tone(tone(node.str("tone")).unwrap_or(Tone::Info));
    if let Some(title) = node.opt_text("title") {
        banner = banner.title(title);
    }
    if let Some(text) = node.opt_text("text") {
        banner = banner.body(text);
    }
    if let Some(action) = node.first("action").cloned() {
        banner = banner.action(view.child(&action, window, cx));
    }
    if let Some(dismiss) = view.action(node, "onDismiss") {
        banner = banner.on_dismiss(move |window, cx| dismiss(window, cx));
    }
    banner.into_any_element()
}

fn inline_alert(node: &Node) -> AnyElement {
    let mut alert = InlineAlert::new().tone(tone(node.str("tone")).unwrap_or(Tone::Warning));
    if let Some(title) = node.opt_text("title") {
        alert = alert.title(title);
    }
    if let Some(text) = node.opt_text("text") {
        alert = alert.body(text);
    }
    if let Some(icon) = node.str("icon").and_then(icon_for) {
        alert = alert.icon(icon);
    }
    alert.into_any_element()
}

fn progress_bar(node: &Node) -> AnyElement {
    let size = match node.str("size") {
        Some("xs") => ProgressSize::Xs,
        Some("md") => ProgressSize::Md,
        _ => ProgressSize::Sm,
    };
    let mut bar = ProgressBar::new(node.eid("progress"))
        .value(node.number("value").unwrap_or(0.) as f32)
        .max(node.number("max").filter(|max| *max > 0.).unwrap_or(100.) as f32)
        .indeterminate(node.flag("indeterminate"))
        .size(size)
        .show_value(node.bool("showValue").unwrap_or(true));
    let tone = match node.str("tone") {
        Some("accent") => Some(ProgressTone::Accent),
        Some("danger") => Some(ProgressTone::Danger),
        Some("ai") => Some(ProgressTone::Ai),
        Some("warning") => Some(ProgressTone::Warning),
        Some("success") => Some(ProgressTone::Success),
        Some("ink") => Some(ProgressTone::Ink),
        _ => None,
    };
    if let Some(tone) = tone {
        bar = bar.tone(tone);
    }
    if let Some(label) = node.opt_text("label") {
        bar = bar.label(label);
    }
    bar.into_any_element()
}

fn progress_steps(node: &Node) -> AnyElement {
    let steps: Vec<ProgressStep> = objects(node.get("steps"))
        .filter_map(|item| {
            let status = match item.get("status").and_then(Value::as_str) {
                Some("error") => StepStatus::Error,
                Some("done") => StepStatus::Done,
                Some("active") => StepStatus::Active,
                _ => StepStatus::Pending,
            };
            let step = ProgressStep::new(field(item, "id")?, field(item, "label")?, status);
            Some(match field(item, "description") {
                Some(description) => step.description(description),
                None => step,
            })
        })
        .collect();
    let orientation = if node.str("orientation") == Some("vertical") {
        StepsOrientation::Vertical
    } else {
        StepsOrientation::Horizontal
    };
    ProgressSteps::new(node.eid("steps"), steps).orientation(orientation).into_any_element()
}

fn empty_state(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let size = if node.str("size") == Some("sm") { EmptyStateSize::Sm } else { EmptyStateSize::Md };
    let mut state = EmptyState::new().size(size);
    if let Some(icon) = node.str("icon").and_then(icon_for) {
        state = state.icon(icon);
    }
    if let Some(title) = node.opt_text("title") {
        state = state.title(title);
    }
    if let Some(description) = node.opt_text("description") {
        state = state.description(description);
    }
    if let Some(actions) = node.first("actions").cloned() {
        state = state.actions(view.child(&actions, window, cx));
    }
    state.into_any_element()
}

fn error_card(view: &A2uiSurface, node: &Node) -> AnyElement {
    let mut card = ErrorCard::new(node.eid("error"), node.text("title"));
    if let Some(message) = node.opt_text("message") {
        card = card.message(message);
    }
    if let Some(stack) = node.opt_text("stack") {
        card = card.stack(stack);
    }
    if let Some(retry) = view.action(node, "onRetry") {
        card = card.on_retry(move |window, cx| retry(window, cx));
    }
    if let Some(report) = view.action(node, "onReport") {
        card = card.on_report(move |window, cx| report(window, cx));
    }
    card.into_any_element()
}

// Navigation.

fn accordion(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    // Section contents are the `items` slot, matched to their item by component id.
    let contents = node.slot("items").to_vec();
    let mut items = Vec::new();
    for item in objects(node.get("items")) {
        let (Some(value), Some(title)) = (field(item, "value"), field(item, "title")) else { continue };
        let mut entry = AccordionItem::new(value, title);
        if let Some(icon) = item_icon(item) {
            entry = entry.icon(icon);
        }
        if let Some(meta) = field(item, "meta") {
            entry = entry.meta(meta);
        }
        let content = item.get("content").and_then(Value::as_str);
        if let Some(child) = content.and_then(|id| contents.iter().find(|child| child.id == id)) {
            entry = entry.content(view.child(child, window, cx));
        }
        items.push(entry);
    }
    let kind = if node.str("type") == Some("single") { AccordionType::Single } else { AccordionType::Multiple };
    let variant = if node.str("variant") == Some("card") { AccordionVariant::Card } else { AccordionVariant::Plain };
    let write = view.writer(node, "value");
    Accordion::new(node.eid("accordion"))
        .items(items)
        .kind(kind)
        .variant(variant)
        .value(strings(&view.value(node, "value")))
        .on_value_change(move |open, window, cx| write(string_list(open), window, cx))
        .into_any_element()
}

fn stepper(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let steps: Vec<StepperStep> = objects(node.get("steps"))
        .filter_map(|item| {
            let step = StepperStep::new(field(item, "id")?, field(item, "label")?);
            Some(match field(item, "description") {
                Some(description) => step.description(description),
                None => step,
            })
        })
        .collect();
    let last = steps.len().saturating_sub(1);
    let current = to_number(&view.value(node, "current"))
        .filter(|index| *index >= 0.)
        .map_or(0, |index| index as usize)
        .min(last);
    let write = view.writer(node, "current");
    let mut stepper = Stepper::new(node.eid("stepper"))
        .steps(steps)
        .current(current)
        .on_current_change(move |index, window, cx| write(crate::functions::number(*index as f64), window, cx));
    if let Some(finish) = view.action(node, "onFinish") {
        stepper = stepper.on_finish(move |window, cx| finish(window, cx));
    }
    // Only the current step's child is built.
    if let Some(child) = node.slot("children").get(current).cloned() {
        stepper = stepper.child(view.child(&child, window, cx));
    }
    stepper.into_any_element()
}
