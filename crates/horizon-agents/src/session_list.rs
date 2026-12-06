//! `SessionList` (web `ai/SessionList.tsx`, GPUIX `ai/SessionList.tsx`): an agent's sessions; a header with "New
//! session", then selectable rows (status dot, title, waiting badge, updated time; branch chip and `+added −removed`
//! on a second line).
//!
//! Web: a listbox, rows `rounded-hz-key px-2.5 py-2 gap-1 text-hz-base`, selected `bg-hz-selected`; one sunken
//! `key-down` highlight glides to the hovered row (`useGlide`). Behaviour: one tab stop with a roving current row
//! (Up/Down/Home/End, clamped), Enter/Space or click selects; the keyboard-focused row shows the focus ring.
//!
//! Native: rows are a virtualized `list()` (row heights are fixed per kind, 34 px one-line and 56 px two-line, so the
//! list's height is known without measuring), so 300 sessions cost what the visible ones cost. The hover highlight
//! is the row's own sunken look (`.hover()` style: `key-down` fill plus its inset shadows) instead of one gliding
//! element: a glide needs every row's top under a scrolled, virtualized list. It jumps between rows as the web
//! does under reduced motion.
//!
//! Value flow (the `TrackList` pattern): the entity holds the selected id, [`SessionList::default_value`] seeds it,
//! [`SessionList::set_value`] sets it from the owner without an echo, and every user change is reported once through
//! [`SessionList::on_value_change`] and [`SessionListEvent::Change`].

use horizon_core::sp;
use horizon_chat::look::{ring, tabular};
use gpui::{
    App, ClickEvent, Context, ElementId, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement, KeyDownEvent,
    ListAlignment, ListState, ParentElement, Render, SharedString, Styled, Window, div, list, prelude::*, px,
};
use horizon_chat::{AgentState, SessionItem};
use horizon_core::components::text::web_text;
use horizon_core::components::{ButtonVariant, Icon, IconButton, IconName};
use horizon_core::{ActiveTheme, Size, interaction, motion};
use horizon_data::{DotStatus, StatusDot};
use std::rc::Rc;

type Listener = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
type NewListener = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// One-line row: `py-2` + an 18 px line. Two-line rows add `gap-1` and the second line (18 px with a branch chip,
/// 14 px with only the counts).
pub const SESSION_ROW_H: f32 = 34.;
/// Two-line row with a branch chip: + `gap-1` + the 18 px chip line.
pub const SESSION_ROW_H2: f32 = 56.;
/// Two-line row with only the change counts: + `gap-1` + a 14 px `text-hz-xs` line.
const SESSION_ROW_H2_CHANGES: f32 = 52.;
/// The header: `h-9` + the `gap-1` below it.
const HEADER_H: f32 = 36.;
const GAP: f32 = 4.;

pub enum SessionListEvent {
    Change(SharedString),
    New,
}

/// Web `DOT`.
fn dot_status(state: AgentState) -> DotStatus {
    match state {
        AgentState::Idle => DotStatus::Idle,
        AgentState::Thinking | AgentState::Acting => DotStatus::Ai,
        AgentState::Waiting => DotStatus::Warning,
        AgentState::Error => DotStatus::Error,
        AgentState::Done => DotStatus::Success,
    }
}

fn row_height(item: &SessionItem) -> f32 {
    match (&item.branch, &item.changes) {
        (Some(_), _) => SESSION_ROW_H2,
        (None, Some(_)) => SESSION_ROW_H2_CHANGES,
        (None, None) => SESSION_ROW_H,
    }
}

pub struct SessionList {
    id: ElementId,
    sessions: Rc<[SessionItem]>,
    value: Option<SharedString>,
    /// The roving row (keyboard position).
    current: Option<usize>,
    max_height: Option<f32>,
    animated: bool,
    list: ListState,
    focus: FocusHandle,
    on_change: Option<Listener>,
    on_new: Option<NewListener>,
}

impl EventEmitter<SessionListEvent> for SessionList {}

impl SessionList {
    pub fn new(id: impl Into<ElementId>, sessions: impl IntoIterator<Item = SessionItem>, cx: &mut Context<Self>) -> Self {
        let sessions: Rc<[SessionItem]> = sessions.into_iter().collect();
        let list = ListState::new(sessions.len(), ListAlignment::Top, px(200.));
        SessionList {
            id: id.into(),
            sessions,
            value: None,
            current: None,
            max_height: None,
            animated: true,
            list,
            focus: cx.focus_handle().tab_stop(true),
            on_change: None,
            on_new: None,
        }
    }

    /// The initially selected id (uncontrolled start).
    pub fn default_value(mut self, id: impl Into<SharedString>) -> Self {
        self.value = Some(id.into());
        self
    }

    /// Caps the rows' height; longer lists scroll (virtualized). Default: as tall as the rows.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// The AI status dots pulse. Default true; off (or reduced motion) shows them still.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn on_value_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    /// Shows the header's "New session" button; called when it is pressed.
    pub fn on_new(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_new = Some(Rc::new(listener));
        self
    }

    pub fn value(&self) -> Option<&SharedString> {
        self.value.as_ref()
    }

    pub fn sessions(&self) -> &[SessionItem] {
        &self.sessions
    }

    /// Controlled update from the owner: emits nothing.
    pub fn set_value(&mut self, id: Option<SharedString>, cx: &mut Context<Self>) {
        if self.value != id {
            self.value = id;
            cx.notify();
        }
    }

    pub fn set_animated(&mut self, animated: bool, cx: &mut Context<Self>) {
        if self.animated != animated {
            self.animated = animated;
            cx.notify();
        }
    }

    pub fn set_sessions(&mut self, sessions: impl IntoIterator<Item = SessionItem>, cx: &mut Context<Self>) {
        self.sessions = sessions.into_iter().collect();
        self.current = None;
        self.list.reset(self.sessions.len());
        cx.notify();
    }

    /// Height of the rows (before `max_height`).
    pub fn rows_height(&self) -> f32 {
        self.sessions.iter().map(row_height).sum()
    }

    /// Total height: header, gap and the (capped) rows. A definite size for `.cached(..)` embedding.
    pub fn height(&self) -> f32 {
        let rows = self.rows_height();
        HEADER_H + GAP + self.max_height.map_or(rows, |max| rows.min(max))
    }

    fn roving_row(&self) -> Option<usize> {
        self.current
            .or_else(|| self.value.as_ref().and_then(|v| self.sessions.iter().position(|s| s.id == *v)))
            .or((!self.sessions.is_empty()).then_some(0))
    }

    fn select(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.sessions.get(row) else { return };
        let id = item.id.clone();
        self.current = Some(row);
        if self.value.as_ref() != Some(&id) {
            self.value = Some(id.clone());
            cx.emit(SessionListEvent::Change(id.clone()));
            if let Some(listener) = self.on_change.clone() {
                listener(&id, window, cx);
            }
        }
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = event.keystroke.modifiers;
        if m.control || m.platform || m.alt {
            return;
        }
        let count = self.sessions.len();
        if count == 0 {
            return;
        }
        let from = self.roving_row();
        let to = match event.keystroke.key.as_str() {
            "down" => Some(from.map_or(0, |at| (at + 1).min(count - 1))),
            "up" => Some(from.map_or(0, |at| at.saturating_sub(1))),
            "home" => Some(0),
            "end" => Some(count - 1),
            "enter" | "space" => {
                if let Some(row) = from {
                    cx.stop_propagation();
                    self.select(row, window, cx);
                }
                return;
            }
            _ => None,
        };
        if let Some(to) = to {
            cx.stop_propagation();
            self.current = Some(to);
            self.list.scroll_to_reveal_item(to);
            cx.notify();
        }
    }

    fn click(&mut self, row: usize, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.select(row, window, cx);
    }

    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let item = &self.sessions[ix];
        let selected = self.value.as_ref() == Some(&item.id);
        let ring_here = self.focus.is_focused(window) && window.last_input_was_keyboard() && self.roving_row() == Some(ix);
        let pulse = self.animated && !motion::reduced(cx);
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let radius = theme.radius.key;
        let highlight = theme.depth.highlight.clone();
        let down_fill = highlight.face.background().expect("highlight face is solid or vertical");
        let down_shadows = highlight.box_shadows();
        let surface = c.surface;
        let second = (item.branch.is_some() || item.changes.is_some()).then(|| {
            div()
                .flex()
                .min_w_0()
                .h(px(if item.branch.is_some() { 18. } else { 14. }))
                .items_center()
                .gap(sp(8.))
                // web: pl-[18px]
                .pl(sp(18.))
                .text_size(px(t.xs.size))
                .line_height(px(t.xs.line_height))
                .when_some(item.branch.clone(), |this, branch| {
                    this.child(
                        div()
                            .flex()
                            .h(sp(18.))
                            .min_w_0()
                            .items_center()
                            .gap(sp(4.))
                            .rounded(px(theme.radius.chip))
                            .bg(c.hover_2)
                            .px(sp(6.))
                            .font_family(theme.font.mono.clone())
                            .text_color(c.fg_muted)
                            .child(Icon::new(IconName::GitBranch).size(sp(12.)))
                            .child(div().min_w_0().truncate().child(web_text(branch))),
                    )
                })
                .when_some(item.changes, |this, changes| {
                    this.child(
                        div()
                            .ml_auto()
                            .flex()
                            .flex_none()
                            .gap(sp(6.))
                            .font_family(theme.font.mono.clone())
                            .font_features(tabular())
                            .child(div().text_color(c.success_fg).child(web_text(format!("+{}", changes.added))))
                            .child(div().text_color(c.danger_fg).child(web_text(format!("\u{2212}{}", changes.removed)))),
                    )
                })
        });
        let row_id = item.id.clone();
        div()
            .id(row_id)
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .justify_center()
            .gap(sp(4.))
            .h(px(row_height(item)))
            .px(sp(10.))
            .py(sp(8.))
            .rounded(px(radius))
            .text_size(px(t.base.size))
            .line_height(px(t.base.line_height))
            .text_color(c.fg)
            .cursor_default()
            .when(selected, |this| this.bg(c.selected))
            .hover(move |s| s.bg(down_fill).shadow(down_shadows.clone()))
            .on_click(cx.listener(move |list, event: &ClickEvent, window, cx| list.click(ix, event, window, cx)))
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(sp(10.))
                    .child(div().flex().flex_none().child(
                        StatusDot::new(dot_status(item.status)).pulse(pulse).id((self.id.clone(), item.id.clone())),
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .font_weight(if item.unread { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .child(web_text(item.title.clone())),
                    )
                    .when(item.status == AgentState::Waiting, |this| {
                        this.child(div().size(sp(8.)).flex_none().rounded_full().bg(c.warning).shadow(vec![ring(2., surface)]))
                    })
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(t.xs.size))
                            .line_height(px(t.xs.line_height))
                            .text_color(c.fg_subtle)
                            .font_features(tabular())
                            .child(web_text(item.updated.clone())),
                    ),
            )
            .children(second)
            .when(ring_here, |this| this.child(interaction::focus_ring(radius, c.focus_ring)))
            .into_any_element()
    }
}

impl Focusable for SessionList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SessionList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows_height();
        let rows_h = self.max_height.map_or(rows, |max| rows.min(max));
        let on_new = self.on_new.clone();
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .min_w_0()
            .gap(sp(GAP))
            .font_family(theme.font.sans.clone())
            .child(
                div()
                    .flex()
                    .h(px(HEADER_H))
                    .items_center()
                    .justify_between()
                    .pl(sp(10.))
                    .pr(sp(4.))
                    .child(
                        div()
                            .text_size(px(t.base.size))
                            .line_height(px(t.base.line_height))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg)
                            .child(web_text("Sessions")),
                    )
                    .child(
                        IconButton::new((self.id.clone(), "new"), IconName::Plus)
                            .label("New session")
                            .size(Size::Sm)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(move |_, _, window, cx| {
                                cx.emit(SessionListEvent::New);
                                if let Some(listener) = on_new.clone() {
                                    listener(window, cx);
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .id((self.id.clone(), "rows"))
                    .h(px(rows_h))
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(Self::on_key))
                    .child(list(self.list.clone(), cx.processor(Self::render_row)).size_full()),
            )
    }
}
