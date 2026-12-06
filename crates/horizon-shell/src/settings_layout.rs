//! `SettingsLayout` (web `shell/SettingsLayout.tsx`; GPUIX `shell/SettingsLayout.tsx`): the settings window body: a
//! searchable page tree on the left, the breadcrumb title and the page on the right, an action footer.
//!
//! Web: `flex min-h-0 overflow-hidden rounded-hz-card bg-hz-surface shadow-hz-1`. Aside `w-60 flex-col bg-hz-panel`:
//! a small `SearchField` ("Search settings", `p-2.5`), then the page `Tree` (no icons, no indent guides, badges). Main
//! column: header `h-12 gap-2.5 px-6` with the path as an `text-hz-lg font-semibold` title (`fg-muted` parents,
//! `fg-subtle` " › " separators, `fg` page) and a warning "Modified" badge when `modified`; the page (`overflow-auto px-6
//! pb-6 pt-2`; default "No options on this page yet." in `text-hz-md fg-muted`); footer `hz-hairline-t h-14 justify-end
//! gap-2 px-6` (default Cancel ghost, Apply secondary enabled only when modified, OK primary).
//!
//! Search (web `filterTree`): keeps the nodes whose label fuzzy-matches, the ones with a matching descendant, and
//! everything under a matching node; matched labels are emphasised (`Highlight`) and every shown group is expanded
//! while a query is set. Without a query the tree shows the groups the user left open (all groups start open; groups
//! that appear with `set_tree` start open too). No match: "No settings match "q"".
//!
//! Value flow: the entity holds the selection and the query; `default_selected` / `default_search` seed them,
//! `set_selected` / `set_search` set them without an echo, user changes go to `on_selected_change` /
//! `on_search_change`.

use horizon_core::sp;
use crate::util::hairline_top;
use gpui::{
    AnyElement, App, AppContext, Context, ElementId, Entity, FontWeight, HighlightStyle, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, StyledText, Styled, WeakEntity,
    Window, div, prelude::*, px,
};
use horizon_core::components::{Badge, BadgeSize, Button, ButtonVariant};
use horizon_core::infra::field::FieldSize;
use horizon_core::{ActiveTheme, Surface, Tone};
use horizon_core::components::text::web_text;
use horizon_fields::SearchField;
use horizon_overlays::fuzzy::fuzzy_match;
use horizon_tables::{Tree, TreeNode};
use std::rc::Rc;

/// One page or group of pages (web `SettingsNode`).
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsNode {
    pub id: SharedString,
    pub label: SharedString,
    pub children: Vec<SettingsNode>,
    /// A small neutral badge after the label (a count).
    pub badge: Option<SharedString>,
}

impl SettingsNode {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        SettingsNode { id: id.into(), label: label.into(), children: Vec::new(), badge: None }
    }

    pub fn children(mut self, children: impl IntoIterator<Item = SettingsNode>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }
}

/// The web `DEFAULT_TREE`: Workspace, Editor, Extensions, Source control, Build and Apollo.
pub fn default_settings_tree() -> Vec<SettingsNode> {
    let n = SettingsNode::new;
    vec![
        n("workspace", "Workspace").children([n("workspace-appearance", "Appearance"), n("workspace-shortcuts", "Shortcuts")]),
        n("editor", "Editor").children([
            n("editor-general", "General"),
            n("editor-font", "Font"),
            n("editor-theme", "Theme"),
            n("editor-formatting", "Formatting"),
        ]),
        n("extensions", "Extensions").badge("12"),
        n("source", "Source control").children([n("source-git", "Git"), n("source-remotes", "Remotes")]),
        n("build", "Build"),
        n("apollo", "Apollo").children([
            n("apollo-models", "Models"),
            n("apollo-context", "Context"),
            n("apollo-permissions", "Permissions"),
        ]),
    ]
}

/// Ids of the nodes with children, depth first (web `groupIds`).
fn group_ids(nodes: &[SettingsNode], out: &mut Vec<SharedString>) {
    for n in nodes {
        if !n.children.is_empty() {
            out.push(n.id.clone());
            group_ids(&n.children, out);
        }
    }
}

fn path_to(nodes: &[SettingsNode], id: &str, trail: &mut Vec<SharedString>) -> bool {
    for n in nodes {
        trail.push(n.label.clone());
        if n.id == id || path_to(&n.children, id, trail) {
            return true;
        }
        trail.pop();
    }
    false
}

/// Web `filterTree`: the tree nodes to show for `query` (empty = all), with match ranges, and the shown group ids.
pub(crate) fn filter_tree(nodes: &[SettingsNode], query: &str, under_match: bool, groups: &mut Vec<SharedString>) -> Vec<TreeNode> {
    nodes
        .iter()
        .filter_map(|n| {
            let hit = if query.is_empty() { None } else { fuzzy_match(query, &n.label) };
            let kids = filter_tree(&n.children, query, under_match || hit.is_some(), groups);
            if !query.is_empty() && !under_match && hit.is_none() && kids.is_empty() {
                return None;
            }
            let mut node = TreeNode::new(n.id.clone(), n.label.clone()).no_icon();
            if let Some(hit) = hit {
                node = node.highlight(hit.ranges);
            }
            if let Some(badge) = &n.badge {
                node = node.badge(badge.clone());
            }
            if !kids.is_empty() {
                groups.push(n.id.clone());
                node = node.children(kids);
            }
            Some(node)
        })
        .collect()
}

type Listener = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type Content = Rc<dyn Fn(&SharedString, &mut Window, &mut App) -> Option<AnyElement>>;
type Footer = Rc<dyn Fn(bool, &mut Window, &mut App) -> Vec<AnyElement>>;

pub struct SettingsLayout {
    id: ElementId,
    tree: Vec<SettingsNode>,
    selected: SharedString,
    query: SharedString,
    /// Groups the user left open (used while no query is set).
    open: Vec<SharedString>,
    /// Every group id seen so far (new ones start open).
    known: Vec<SharedString>,
    shown: usize,
    modified: bool,
    search: Entity<SearchField>,
    nav: Entity<Tree>,
    content: Option<Content>,
    footer: Option<Footer>,
    on_selected_change: Option<Listener>,
    on_search_change: Option<Listener>,
}

impl SettingsLayout {
    pub fn new(id: impl Into<ElementId>, tree: impl IntoIterator<Item = SettingsNode>, cx: &mut Context<Self>) -> Self {
        let id = id.into();
        let tree: Vec<SettingsNode> = tree.into_iter().collect();
        let mut groups = Vec::new();
        group_ids(&tree, &mut groups);
        let selected = tree.first().map(|n| n.id.clone()).unwrap_or_default();
        let this: WeakEntity<Self> = cx.entity().downgrade();
        let search = {
            let this = this.clone();
            cx.new(|cx| {
                SearchField::new((id.clone(), "search"), cx).placeholder("Search settings").size(FieldSize::Sm).on_change(
                    move |value, window, cx| {
                        let _ = this.update(cx, |this, cx| this.search_changed(value.clone(), window, cx));
                    },
                )
            })
        };
        let mut shown_groups = Vec::new();
        let nodes = filter_tree(&tree, "", false, &mut shown_groups);
        let shown = nodes.len();
        let nav = {
            let (select, expand) = (this.clone(), this);
            let groups = groups.clone();
            let selected = selected.clone();
            cx.new(|cx| {
                Tree::new((id.clone(), "pages"), nodes, cx)
                    .indent_guides(false)
                    .default_expanded(groups)
                    .default_selected(selected)
                    .on_select(move |id, window, cx| {
                        let _ = select.update(cx, |this, cx| this.select(id.clone(), window, cx));
                    })
                    .on_expanded_change(move |ids, _, cx| {
                        let _ = expand.update(cx, |this, _| {
                            if this.query.trim().is_empty() {
                                this.open = ids.clone();
                            }
                        });
                    })
            })
        };
        SettingsLayout {
            id,
            tree,
            selected,
            query: SharedString::default(),
            open: groups.clone(),
            known: groups,
            shown,
            modified: false,
            search,
            nav,
            content: None,
            footer: None,
            on_selected_change: None,
            on_search_change: None,
        }
    }

    pub fn default_selected(mut self, id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        self.selected = id.into();
        let selected = self.selected.clone();
        self.nav.update(cx, |nav, cx| nav.set_selected(Some(selected), cx));
        self
    }

    /// Starts with this query in the search field (and the tree filtered by it).
    pub fn default_search(mut self, query: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let query = query.into();
        self.search = {
            let this = cx.entity().downgrade();
            let id = self.id.clone();
            let value = query.clone();
            cx.new(|cx| {
                SearchField::new((id, "search"), cx)
                    .placeholder("Search settings")
                    .size(FieldSize::Sm)
                    .default_value(value)
                    .on_change(move |value, window, cx| {
                        let _ = this.update(cx, |this, cx| this.search_changed(value.clone(), window, cx));
                    })
            })
        };
        self.query = query;
        self.refilter(cx);
        self
    }

    /// Shows the "Modified" badge and enables Apply.
    pub fn modified(mut self, modified: bool) -> Self {
        self.modified = modified;
        self
    }

    /// The right pane for the selected page id; `None` falls back to "No options on this page yet.". Called each
    /// render: capture entities created once.
    pub fn content(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) -> Option<AnyElement> + 'static) -> Self {
        self.content = Some(Rc::new(f));
        self
    }

    /// Replaces the footer buttons; receives `modified`.
    pub fn footer(mut self, f: impl Fn(bool, &mut Window, &mut App) -> Vec<AnyElement> + 'static) -> Self {
        self.footer = Some(Rc::new(f));
        self
    }

    pub fn on_selected_change(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_selected_change = Some(Rc::new(f));
        self
    }

    pub fn on_search_change(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_search_change = Some(Rc::new(f));
        self
    }

    pub fn selected(&self) -> &SharedString {
        &self.selected
    }

    pub fn query(&self) -> &SharedString {
        &self.query
    }

    /// The page tree's entity (its visible rows, selection).
    pub fn page_tree(&self) -> &Entity<Tree> {
        &self.nav
    }

    pub fn set_modified(&mut self, modified: bool, cx: &mut Context<Self>) {
        if self.modified != modified {
            self.modified = modified;
            cx.notify();
        }
    }

    /// Controlled update: no listener call.
    pub fn set_selected(&mut self, id: impl Into<SharedString>, cx: &mut Context<Self>) {
        let id = id.into();
        if self.selected != id {
            self.selected = id.clone();
            self.nav.update(cx, |nav, cx| nav.set_selected(Some(id), cx));
            cx.notify();
        }
    }

    /// Controlled update of the query (also shown in the field); no listener call.
    pub fn set_search(&mut self, query: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let query = query.into();
        if self.query == query {
            return;
        }
        self.query = query.clone();
        if let Some(field) = self.search.read(cx).field().cloned() {
            field.update(cx, |field, cx| field.set_value(query, window, cx));
        }
        self.refilter(cx);
        cx.notify();
    }

    /// Replaces the tree; groups that appear start open, ones the user collapsed stay collapsed.
    pub fn set_tree(&mut self, tree: impl IntoIterator<Item = SettingsNode>, cx: &mut Context<Self>) {
        self.tree = tree.into_iter().collect();
        let mut groups = Vec::new();
        group_ids(&self.tree, &mut groups);
        for group in groups {
            if !self.known.contains(&group) {
                self.known.push(group.clone());
                self.open.push(group);
            }
        }
        self.refilter(cx);
        cx.notify();
    }

    fn select(&mut self, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected == id {
            return;
        }
        self.selected = id.clone();
        if let Some(f) = self.on_selected_change.clone() {
            f(&id, window, cx);
        }
        cx.notify();
    }

    fn search_changed(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.query == value {
            return;
        }
        self.query = value.clone();
        self.refilter(cx);
        if let Some(f) = self.on_search_change.clone() {
            f(&value, window, cx);
        }
        cx.notify();
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let query = self.query.trim().to_string();
        let mut groups = Vec::new();
        let nodes = filter_tree(&self.tree, &query, false, &mut groups);
        self.shown = nodes.len();
        let expanded = if query.is_empty() { self.open.clone() } else { groups };
        self.nav.update(cx, |nav, cx| {
            nav.set_nodes(nodes, cx);
            nav.set_expanded(expanded, cx);
        });
    }
}

impl Render for SettingsLayout {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut trail = Vec::new();
        path_to(&self.tree, &self.selected, &mut trail);
        let content = self.content.clone().and_then(|f| f(&self.selected, window, cx));
        let footer = self.footer.clone().map(|f| f(self.modified, window, cx));
        let theme = cx.theme();
        let c = theme.color;
        let radius = theme.radius.card;
        let (lg, md, sm) = (theme.text.lg, theme.text.md, theme.text.sm);

        // The path as one run set: parents fg-muted, separators fg-subtle, the page fg (the h2's colour).
        let mut text = String::new();
        let mut runs = Vec::new();
        let last = trail.len().saturating_sub(1);
        for (i, part) in trail.iter().enumerate() {
            if i > 0 {
                let start = text.len();
                text.push_str(" › ");
                runs.push((start..text.len(), HighlightStyle { color: Some(c.fg_subtle), ..Default::default() }));
            }
            let start = text.len();
            text.push_str(part);
            if i < last {
                runs.push((start..text.len(), HighlightStyle { color: Some(c.fg_muted), ..Default::default() }));
            }
        }
        let title = StyledText::new(text).with_highlights(runs);

        let query = self.query.trim().to_string();
        let tree_body = if self.shown > 0 {
            self.nav.clone().into_any_element()
        } else if !query.is_empty() {
            div()
                .px(sp(16.))
                .py(sp(12.))
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .text_color(c.fg_subtle)
                .child(web_text(SharedString::from(format!("No settings match \"{query}\""))))
                .into_any_element()
        } else {
            div().into_any_element()
        };
        let aside = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(sp(240.))
            .h_full()
            .rounded_l(px(radius))
            .bg(c.panel)
            .child(div().flex_none().p(sp(10.)).child(self.search.clone()))
            .child(div().id((self.id.clone(), "nav")).flex_1().min_h_0().overflow_y_scroll().child(tree_body));
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(10.))
            .h(sp(48.))
            .px(sp(24.))
            .child(
                div()
                    .text_size(px(lg.size))
                    .line_height(px(lg.line_height))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg)
                    .child(web_text(title)),
            )
            .when(self.modified, |this| {
                this.child(Badge::new("Modified").tone(Tone::Warning).size(BadgeSize::Sm))
            });
        let page = content.unwrap_or_else(|| {
            div()
                .text_size(px(md.size))
                .line_height(px(md.line_height))
                .text_color(c.fg_muted)
                .child(web_text("No options on this page yet."))
                .into_any_element()
        });
        let body = div()
            .id((self.id.clone(), "page"))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(sp(24.))
            .pt(sp(8.))
            .pb(sp(24.))
            .child(page);
        let modified = self.modified;
        let footer = footer.unwrap_or_else(|| {
            vec![
                Button::new((self.id.clone(), "cancel"), "Cancel").variant(ButtonVariant::Ghost).into_any_element(),
                Button::new((self.id.clone(), "apply"), "Apply")
                    .variant(ButtonVariant::Secondary)
                    .disabled(!modified)
                    .into_any_element(),
                Button::new((self.id.clone(), "ok"), "OK").variant(ButtonVariant::Primary).into_any_element(),
            ]
        });
        let footer = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .gap(sp(8.))
            .h(sp(56.))
            .px(sp(24.))
            .shadow(vec![hairline_top(c.line)])
            .children(footer);
        let main = div().flex().flex_col().flex_1().min_w_0().h_full().child(header).child(body).child(footer);
        let depth = theme.depth.elevation_on(1, theme.oklch.surface);
        Surface::on(div().flex().size_full().min_h_0(), depth, radius)
            .font_family(theme.font.sans.clone())
            .child(aside)
            .child(main)
    }
}
