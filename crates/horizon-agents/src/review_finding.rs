//! `ReviewFinding` (web `ai/ReviewFinding.tsx`, "Finding card"): one code review finding, ready to act on: severity,
//! title and file:line, the excerpt with the flagged lines tinted, the reasoning, the suggested fix as a diff, Apply fix
//! / Reply / Dismiss, and the replies. The review's other findings collapse into a list under it; choosing one opens it
//! in the card. A resolved or dismissed finding collapses, struck through, with Reopen.
//!
//! Look (desktop / narrow, under 512 px of its own width): cards stack with gap 12. Finding card: `surface`,
//! `shadow-1` + 1 px `line-soft` ring, radius `card`, padding 16 / 14, gap 12. Severity badge 18 high (blocker
//! `danger` fill, major `warning`, minor `info`, nit neutral tints). Location chip 22 high, `hover-2`, mono 12
//! `accent-fg` (right of the header; its own line when narrow). Code blocks: `inset` fill, 1 px `line-soft` ring,
//! radius `card`; header 32 high on `panel`; body mono 12/20 (narrow 11/18 with a right-edge fade), scrolling sideways.
//! Flagged lines: blocker `danger` 11%, major `warning` 12%, minor `info` 11%, nit `hover-2`. Fix: two number
//! columns 34 (narrow 30), a 16 sign column, added rows `success-tint`, removed rows `danger-tint` struck after their
//! indent. Actions 26 high (narrow: each flex 1, 36 high). Other findings: a card of rows (min 40, `line-soft` top
//! lines), each a button.
//!
//! **Stateful** (an entity): the user's Apply fix, Dismiss and Reopen show at once and hold until the host's status for
//! that finding changes; a reply shows at once and stays until the finding's replies change. In the reply field Enter
//! sends and Escape closes it. Not ported: the live-region announcements.

use horizon_core::sp;
use crate::diff_review::strike_after;
use crate::question::{NARROW_BELOW, width_probe};
use crate::thread::{ReplyField, ReplyFieldEvent, ThreadReply, inline_text, thread_messages};
use gpui::{
    AnyElement, App, AppContext, ClipboardItem, Context, ElementId, Entity, FocusHandle, Focusable, Font, FontWeight,
    Hsla,
    IntoElement, ParentElement, Render, SharedString, StrikethroughStyle, Styled, Subscription, Task, TextRun, Window,
    div, font, linear_color_stop, linear_gradient, prelude::*, px, relative,
};
use horizon_chat::look::{Edge, elevation_with_ring, hairline, ring, tabular};
use horizon_core::components::text::web_text;
use horizon_core::components::{Button, ButtonVariant, IconButton, Icon, IconName, Text, TextSize};
use horizon_core::{ActiveTheme, Size, Theme};
use horizon_text::{CodeText, HighlightedLine, Language, LineState, code_runs, highlight_line, highlighted};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FindingSeverity {
    Blocker,
    #[default]
    Major,
    Minor,
    Nit,
}

impl FindingSeverity {
    pub fn label(self) -> &'static str {
        match self {
            FindingSeverity::Blocker => "Blocker",
            FindingSeverity::Major => "Major",
            FindingSeverity::Minor => "Minor",
            FindingSeverity::Nit => "Nit",
        }
    }

    fn icon(self) -> IconName {
        match self {
            FindingSeverity::Blocker => IconName::Error,
            FindingSeverity::Major => IconName::Warning,
            FindingSeverity::Minor => IconName::Info,
            FindingSeverity::Nit => IconName::Minus,
        }
    }

    /// Badge (fill, text).
    fn badge(self, theme: &Theme) -> (Hsla, Hsla) {
        let c = &theme.color;
        match self {
            FindingSeverity::Blocker => (c.danger, c.on_fill),
            FindingSeverity::Major => (c.warning_tint, c.warning_fg),
            FindingSeverity::Minor => (c.info_tint, c.info_fg),
            FindingSeverity::Nit => (c.hover_2, c.fg_muted),
        }
    }

    /// The flagged lines' fill.
    fn line(self, theme: &Theme) -> Hsla {
        let c = &theme.color;
        match self {
            FindingSeverity::Blocker => c.danger.opacity(0.11),
            FindingSeverity::Major => c.warning.opacity(0.12),
            FindingSeverity::Minor => c.info.opacity(0.11),
            FindingSeverity::Nit => c.hover_2,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FindingStatus {
    #[default]
    Open,
    /// Apply fix busy; Reply and Dismiss disabled.
    Applying,
    Resolved,
    Dismissed,
}

impl FindingStatus {
    pub fn settled(self) -> bool {
        matches!(self, FindingStatus::Resolved | FindingStatus::Dismissed)
    }
}

/// One finding (web `Finding`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Finding {
    pub id: SharedString,
    pub severity: FindingSeverity,
    pub title: SharedString,
    /// Path of the file ("src/payments/retry.ts").
    pub file: SharedString,
    /// First flagged line.
    pub line: u32,
    /// Last flagged line, when the finding spans several.
    pub end_line: Option<u32>,
    /// Who found it: "Found by Reviewer".
    pub reviewer: Option<SharedString>,
    /// The kind of problem: "correctness", "security", "style".
    pub category: Option<SharedString>,
    /// Source around the flagged lines; its first line is `code_start`.
    pub code: Option<SharedString>,
    pub code_start: Option<u32>,
    /// Why it is a problem and what to do (`inline code` in backticks).
    pub reasoning: Option<SharedString>,
    /// The suggested fix as unified diff lines (each starting with "+", "-" or a space). Shows Apply fix.
    pub fix: Vec<SharedString>,
    /// Line number of the fix's first line, on both sides. Defaults to `code_start`.
    pub fix_start: Option<u32>,
    pub status: FindingStatus,
    /// Shown on a resolved or dismissed finding ("Fixed in 3f2c1a9").
    pub resolution: Option<SharedString>,
    pub replies: Vec<ThreadReply>,
}

impl Finding {
    pub fn new(
        id: impl Into<SharedString>,
        severity: FindingSeverity,
        title: impl Into<SharedString>,
        file: impl Into<SharedString>,
        line: u32,
    ) -> Self {
        Finding { id: id.into(), severity, title: title.into(), file: file.into(), line, ..Default::default() }
    }

    pub fn end_line(mut self, line: u32) -> Self {
        self.end_line = Some(line);
        self
    }

    pub fn reviewer(mut self, reviewer: impl Into<SharedString>) -> Self {
        self.reviewer = Some(reviewer.into());
        self
    }

    pub fn category(mut self, category: impl Into<SharedString>) -> Self {
        self.category = Some(category.into());
        self
    }

    pub fn code(mut self, code: impl Into<SharedString>, start: u32) -> Self {
        self.code = Some(code.into());
        self.code_start = Some(start);
        self
    }

    pub fn reasoning(mut self, reasoning: impl Into<SharedString>) -> Self {
        self.reasoning = Some(reasoning.into());
        self
    }

    pub fn fix(mut self, lines: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.fix = lines.into_iter().map(Into::into).collect();
        self
    }

    pub fn fix_start(mut self, line: u32) -> Self {
        self.fix_start = Some(line);
        self
    }

    pub fn status(mut self, status: FindingStatus) -> Self {
        self.status = status;
        self
    }

    pub fn resolution(mut self, resolution: impl Into<SharedString>) -> Self {
        self.resolution = Some(resolution.into());
        self
    }

    pub fn replies(mut self, replies: impl IntoIterator<Item = ThreadReply>) -> Self {
        self.replies = replies.into_iter().collect();
        self
    }

    /// "43" or "43–45".
    pub fn span(&self) -> String {
        match self.end_line.filter(|end| *end != self.line) {
            Some(end) => format!("{}–{end}", self.line),
            None => self.line.to_string(),
        }
    }
}

fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// One fix row: its line, sign and numbers (web `FixRow`).
struct FixRow {
    text: String,
    sign: Option<char>,
    old: Option<u32>,
    new: Option<u32>,
}

fn fix_rows(f: &Finding) -> Vec<FixRow> {
    let mut o = f.fix_start.or(f.code_start).unwrap_or(f.line);
    let mut n = o;
    f.fix
        .iter()
        .map(|raw| {
            let sign = raw.chars().next().filter(|ch| *ch == '+' || *ch == '-');
            let text = if sign.is_some() || raw.starts_with(' ') { raw[1..].to_owned() } else { raw.to_string() };
            match sign {
                Some('+') => {
                    n += 1;
                    FixRow { text, sign, old: None, new: Some(n - 1) }
                }
                Some(_) => {
                    o += 1;
                    FixRow { text, sign, old: Some(o - 1), new: None }
                }
                None => {
                    o += 1;
                    n += 1;
                    FixRow { text, sign, old: Some(o - 1), new: Some(n - 1) }
                }
            }
        })
        .collect()
}

type IdHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type ReplyHandler = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;

pub struct ReviewFinding {
    id: SharedString,
    findings: Vec<Finding>,
    /// The open finding (controlled by [`ReviewFinding::set_active`], else the user's choice); picked on first render.
    active: Option<SharedString>,
    /// The user's status per finding and the host status it was made over.
    local: HashMap<SharedString, (FindingStatus, FindingStatus)>,
    /// The user's replies per finding and the host replies they were added to.
    echo: HashMap<SharedString, (Vec<ThreadReply>, Vec<ThreadReply>)>,
    apply_hint: Option<SharedString>,
    disabled: bool,
    replying: bool,
    copied: bool,
    narrow: bool,
    reply_field: Option<Entity<ReplyField>>,
    focus: FocusHandle,
    copy_timer: Option<Task<()>>,
    on_active_change: Option<IdHandler>,
    on_apply_fix: Option<IdHandler>,
    on_reply: Option<ReplyHandler>,
    on_dismiss: Option<IdHandler>,
    on_reopen: Option<IdHandler>,
    _subscriptions: Vec<Subscription>,
}

impl ReviewFinding {
    fn eid(&self) -> ElementId {
        ElementId::Name(self.id.clone())
    }

    pub fn new(id: impl Into<SharedString>, findings: impl IntoIterator<Item = Finding>, cx: &mut Context<Self>) -> Self {
        ReviewFinding {
            id: id.into(),
            findings: findings.into_iter().collect(),
            active: None,
            local: HashMap::new(),
            echo: HashMap::new(),
            apply_hint: None,
            disabled: false,
            replying: false,
            copied: false,
            narrow: false,
            reply_field: None,
            focus: cx.focus_handle(),
            copy_timer: None,
            on_active_change: None,
            on_apply_fix: None,
            on_reply: None,
            on_dismiss: None,
            on_reopen: None,
            _subscriptions: Vec::new(),
        }
    }

    /// The finding open at first (default: the first unresolved).
    pub fn default_active(mut self, id: impl Into<SharedString>) -> Self {
        self.active = Some(id.into());
        self
    }

    /// A note beside the actions ("Apply commits the fix to this branch").
    pub fn apply_hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.apply_hint = Some(hint.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_active_change(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_active_change = Some(Rc::new(handler));
        self
    }

    pub fn on_apply_fix(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_apply_fix = Some(Rc::new(handler));
        self
    }

    /// Called with the finding id and each reply.
    pub fn on_reply(mut self, handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_reply = Some(Rc::new(handler));
        self
    }

    pub fn on_dismiss(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    pub fn on_reopen(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_reopen = Some(Rc::new(handler));
        self
    }

    /* ---- controlled updates */

    pub fn set_findings(&mut self, findings: Vec<Finding>, cx: &mut Context<Self>) {
        if self.findings != findings {
            self.findings = findings;
            cx.notify();
        }
    }

    /// The open finding (`None` keeps the current one).
    pub fn set_active(&mut self, id: Option<SharedString>, cx: &mut Context<Self>) {
        if id.is_some() && self.active != id {
            self.active = id;
            self.replying = false;
            cx.notify();
        }
    }

    pub fn set_apply_hint(&mut self, hint: Option<SharedString>, cx: &mut Context<Self>) {
        if self.apply_hint != hint {
            self.apply_hint = hint;
            cx.notify();
        }
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            cx.notify();
        }
    }

    /* ---- reads */

    /// A finding's status as shown: the user's change until the host's status changes.
    pub fn status_of(&self, f: &Finding) -> FindingStatus {
        match self.local.get(&f.id) {
            Some((base, status)) if *base == f.status => *status,
            _ => f.status,
        }
    }

    /// The open finding's id.
    pub fn active(&self) -> Option<&SharedString> {
        self.active_finding().map(|f| &f.id)
    }

    pub fn is_replying(&self) -> bool {
        self.replying
    }

    fn first(&self) -> Option<&Finding> {
        self.findings.iter().find(|f| !self.status_of(f).settled()).or(self.findings.first())
    }

    fn active_finding(&self) -> Option<&Finding> {
        self.active.as_ref().and_then(|id| self.findings.iter().find(|f| f.id == *id)).or_else(|| self.first())
    }

    /// A finding's replies as shown: the host's and the user's not taken in yet.
    pub fn replies_of(&self, f: &Finding) -> Vec<ThreadReply> {
        let echo = self.echo.get(&f.id).filter(|(base, _)| *base == f.replies).map(|(_, r)| r.as_slice()).unwrap_or(&[]);
        f.replies.iter().chain(echo).cloned().collect()
    }

    /* ---- actions */

    fn set_status(&mut self, id: &SharedString, status: FindingStatus, window: &mut Window, cx: &mut Context<Self>) {
        let Some(base) = self.findings.iter().find(|f| f.id == *id).map(|f| f.status) else { return };
        self.local.insert(id.clone(), (base, status));
        // The buttons unmount: keep focus in the component.
        if self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    pub fn apply_fix(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.set_status(id, FindingStatus::Resolved, window, cx);
        if let Some(handler) = self.on_apply_fix.clone() {
            handler(id, window, cx);
        }
    }

    pub fn dismiss(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.replying = false;
        self.set_status(id, FindingStatus::Dismissed, window, cx);
        if let Some(handler) = self.on_dismiss.clone() {
            handler(id, window, cx);
        }
    }

    pub fn reopen(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.set_status(id, FindingStatus::Open, window, cx);
        if let Some(handler) = self.on_reopen.clone() {
            handler(id, window, cx);
        }
    }

    /// Opens another finding in the card.
    pub fn open(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.replying = false;
        self.active = Some(id.clone());
        window.focus(&self.focus, cx);
        cx.notify();
        if let Some(handler) = self.on_active_change.clone() {
            handler(id, window, cx);
        }
    }

    pub fn reply(&mut self, id: &SharedString, text: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(base) = self.findings.iter().find(|f| f.id == *id).map(|f| f.replies.clone()) else { return };
        let entry = self.echo.entry(id.clone()).or_insert_with(|| (base.clone(), Vec::new()));
        if entry.0 != base {
            *entry = (base, Vec::new());
        }
        entry.1.push(ThreadReply::new("You", text.clone()));
        cx.notify();
        if let Some(handler) = self.on_reply.clone() {
            handler(id, &text, window, cx);
        }
    }

    pub fn start_reply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.replying = true;
        let field = self.reply_field(window, cx);
        field.update(cx, |field, cx| field.focus(window, cx));
        cx.notify();
    }

    fn copy(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = true;
        cx.notify();
        self.copy_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(1500)).await;
            this.update(cx, |this, cx| {
                this.copied = false;
                cx.notify();
            })
            .ok();
        }));
    }

    fn reply_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<ReplyField> {
        if let Some(field) = &self.reply_field {
            return field.clone();
        }
        let id = format!("{}-reply", self.id);
        let field = cx.new(|cx| ReplyField::new(id, "Reply to the reviewer…", window, cx).cancellable(true));
        let subscription = cx.subscribe_in(&field, window, |this, _, event: &ReplyFieldEvent, window, cx| match event {
            ReplyFieldEvent::Send(text) => {
                if let Some(id) = this.active().cloned() {
                    this.reply(&id, text.clone(), window, cx);
                }
            }
            ReplyFieldEvent::Cancel => {
                this.replying = false;
                window.focus(&this.focus, cx);
                cx.notify();
            }
        });
        self._subscriptions.push(subscription);
        self.reply_field = Some(field.clone());
        field
    }

    /* ---- parts */

    fn location(&self, f: &Finding, theme: &Theme) -> gpui::Div {
        let c = &theme.color;
        div()
            .flex()
            .flex_none()
            .h(sp(22.)) // web: `h-[22px]`
            .items_center()
            .gap(sp(5.)) // web: `gap-[5px]`
            .rounded(px(theme.radius.chip))
            .bg(c.hover_2)
            .px(sp(8.))
            .font_family(theme.font.mono.clone())
            .text_size(px(theme.text.sm.size))
            .line_height(px(theme.text.sm.line_height))
            .text_color(c.accent_fg)
            .child(Icon::new(IconName::FileCode).size(sp(12.)))
            .child(div().min_w_0().truncate().child(web_text(SharedString::from(format!("{}:{}", f.file, f.span())))))
    }

    fn excerpt(&self, f: &Finding, code: &str, cx: &mut App) -> gpui::Div {
        let language = Language::from_path(&f.file);
        let lines = highlighted(code, language, cx);
        let theme = cx.theme();
        let c = &theme.color;
        let start = f.code_start.unwrap_or(f.line);
        let end = f.end_line.unwrap_or(f.line);
        let last = start + lines.len().saturating_sub(1) as u32;
        let name = base_name(&f.file);
        let mono = font(theme.font.mono.clone());
        let narrow = self.narrow;
        let flag = f.severity.line(theme);
        let rows = lines.iter().enumerate().map(|(i, line)| {
            let n = start + i as u32;
            let flagged = n >= f.line && n <= end;
            let (text, runs) = code_text(line, false, &mono, theme);
            div()
                .flex()
                .when(flagged, |d| d.bg(flag))
                .child(number(Some(n), if narrow { 30. } else { 40. }, if narrow { 8. } else { 12. }, theme))
                .child(div().flex_none().pr(sp(12.)).child(CodeText::new(text, runs)))
        });
        let head = block_head(theme)
            .child(Icon::new(IconName::FileCode).size(sp(14.)).color(c.fg_muted))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme.text.sm.size))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg)
                    .child(web_text(SharedString::from(name.to_owned()))),
            )
            .when(language != Language::Plain, |this| {
                let ext = name.rsplit('.').next().unwrap_or(name).to_owned();
                this.child(Text::new(ext).size(TextSize::Xs).caps().tracking(0.12).color(c.fg_subtle))
            })
            .child(div().flex_1())
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme.text.xs.size))
                    .text_color(c.fg_subtle)
                    .child(web_text(SharedString::from(format!("lines {start}–{last}")))),
            );
        block(theme, head, (self.eid(), "excerpt").into(), narrow, rows.map(IntoElement::into_any_element).collect())
    }

    fn fix(&self, f: &Finding, cx: &mut Context<Self>) -> gpui::Div {
        let language = Language::from_path(&f.file);
        let rows = fix_rows(f);
        let added = rows.iter().filter(|r| r.sign == Some('+')).count();
        let removed = rows.iter().filter(|r| r.sign == Some('-')).count();
        let after: String =
            rows.iter().filter(|r| r.sign != Some('-')).map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n");
        // Each fix line on its own, from a fresh state (web `highlight(text, lang)[0]`).
        let highlighted_rows: Vec<HighlightedLine> =
            rows.iter().map(|r| highlight_line(&r.text, language, LineState::default()).0).collect();
        let copied = self.copied;
        let copy = IconButton::new((self.eid(), "copy"), if copied { IconName::Check } else { IconName::Copy })
            .label(if copied { "Copied" } else { "Copy fix" })
            .size(Size::Sm)
            .round(true)
            .when(copied, |b| b.text_color(cx.theme().color.success_fg))
            .on_click(cx.listener(move |this, _, _, cx| this.copy(after.clone(), cx)));
        let theme = cx.theme();
        let c = &theme.color;
        let narrow = self.narrow;
        let mono = font(theme.font.mono.clone());
        let num_w = if narrow { 30. } else { 34. };
        let body = rows.iter().zip(highlighted_rows.iter()).map(|(r, line)| {
            let (text, runs) = code_text(line, r.sign == Some('-'), &mono, theme);
            let (fill, sign_color) = match r.sign {
                Some('+') => (Some(c.success_tint), c.success_fg),
                Some(_) => (Some(c.danger_tint), c.danger_fg),
                None => (None, c.fg),
            };
            let sign = match r.sign {
                Some('-') => "−",
                Some('+') => "+",
                _ => "",
            };
            div()
                .flex()
                .when_some(fill, |d, fill| d.bg(fill))
                .child(number(r.old, num_w, 8., theme))
                .child(number(r.new, num_w, 8., theme))
                .child(div().w(sp(16.)).flex_none().flex().justify_center().text_color(sign_color).child(web_text(sign)))
                .child(div().flex_none().pr(sp(12.)).child(CodeText::new(text, runs)))
                .into_any_element()
        });
        let head = block_head(theme)
            .child(Icon::new(IconName::Wand).size(sp(14.)).color(c.ai_2))
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme.text.sm.size))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg)
                    .child(web_text("Suggested fix")),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .font_family(theme.font.mono.clone())
                    .text_size(px(theme.text.xs.size))
                    .font_weight(FontWeight::MEDIUM)
                    .child(div().text_color(c.success_fg).child(web_text(SharedString::from(format!("+{added}")))))
                    .child(web_text(" "))
                    .child(div().text_color(c.danger_fg).child(web_text(SharedString::from(format!("−{removed}"))))),
            )
            .child(div().flex_1())
            .child(copy);
        block(theme, head, (self.eid(), "fix").into(), narrow, body.collect())
    }

    /// A resolved or dismissed finding's row content: icon, struck title, how it ended, Reopen.
    fn settled(&self, f: &Finding, status: FindingStatus, stacked: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let note = f.resolution.clone().unwrap_or_else(|| {
            if status == FindingStatus::Dismissed { "Dismissed".into() } else { "Resolved".into() }
        });
        let id = f.id.clone();
        let reopen = Button::new((self.eid(), SharedString::from(format!("reopen-{}", f.id))), "Reopen")
            .variant(ButtonVariant::Ghost)
            .size(Size::Sm)
            .disabled(self.disabled)
            .on_click(cx.listener(move |this, _, window, cx| this.reopen(&id, window, cx)));
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let narrow = self.narrow;
        let icon = if status == FindingStatus::Dismissed {
            Icon::new(IconName::Ban).size(sp(16.)).color(c.fg_subtle)
        } else {
            Icon::new(IconName::Success).size(sp(16.)).color(c.success)
        };
        let column = stacked || narrow;
        vec![
            div().flex_none().when(!narrow, |d| d.mx(sp(28.))).child(icon).into_any_element(), // web: `mx-7`
            div()
                .flex()
                .min_w_0()
                .flex_1()
                .when(column, |d| d.flex_col())
                .when(!column, |d| d.items_center().gap(sp(10.)))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_size(px(t.sm.size))
                        .line_height(px(t.sm.line_height))
                        .text_color(c.fg_muted)
                        .line_through()
                        .text_decoration_color(c.fg_subtle)
                        .child(web_text(f.title.clone())),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(t.xs.size))
                        .line_height(px(t.xs.line_height))
                        .text_color(c.fg_subtle)
                        .child(web_text(note)),
                )
                .into_any_element(),
            reopen.into_any_element(),
        ]
    }

    fn card(&mut self, f: &Finding, status: FindingStatus, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let narrow = self.narrow;
        let busy = self.disabled || status == FindingStatus::Applying;
        let has_fix = !f.fix.is_empty();
        let excerpt = f.code.clone().map(|code| self.excerpt(f, &code, cx));
        let fix = has_fix.then(|| self.fix(f, cx));
        let replies = self.replies_of(f);
        let reply = self.replying.then(|| {
            let field = self.reply_field(window, cx);
            let disabled = self.disabled;
            field.update(cx, |field, cx| field.set_disabled(disabled, cx));
            field
        });
        let action = |b: Button| {
            if narrow { b.size(Size::Lg).px(sp(16.)).flex_1() } else { b.size(Size::Sm) }
        };
        let (apply_id, dismiss_id) = (f.id.clone(), f.id.clone());
        let apply = has_fix.then(|| {
            action(Button::new((self.eid(), "apply"), "Apply fix"))
                .variant(ButtonVariant::Primary)
                .leading(IconName::Check)
                .loading(status == FindingStatus::Applying)
                .disabled(self.disabled)
                .on_click(cx.listener(move |this, _, window, cx| this.apply_fix(&apply_id, window, cx)))
        });
        let reply_button = action(Button::new((self.eid(), "reply"), "Reply"))
            .variant(ButtonVariant::Secondary)
            .leading(IconName::Reply)
            .disabled(busy)
            .on_click(cx.listener(|this, _, window, cx| this.start_reply(window, cx)));
        let dismiss = action(Button::new((self.eid(), "dismiss"), "Dismiss"))
            .variant(ButtonVariant::Ghost)
            .leading(IconName::Close)
            .disabled(busy)
            .on_click(cx.listener(move |this, _, window, cx| this.dismiss(&dismiss_id, window, cx)));
        // The reasoning's code chips use the 13px-prose inline font.
        horizon_chat::register_inline_fonts(cx);
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let found: Vec<String> = f
            .reviewer
            .iter()
            .map(|r| format!("Found by {r}"))
            .chain(f.category.iter().map(ToString::to_string))
            .collect();
        let found = found.join(" · ");
        let header = div()
            .flex()
            .items_start()
            .gap(sp(10.))
            .child(div().mt(sp(1.)).flex().child(severity_badge(f.severity, None, theme))) // optical: web `mt-px`
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .gap(sp(2.))
                    .child(
                        div()
                            .text_size(px(t.md.size))
                            .line_height(px(t.md.line_height))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.fg)
                            .child(web_text(f.title.clone())),
                    )
                    .when(!found.is_empty(), |this| {
                        this.child(
                            div()
                                .text_size(px(t.xs.size))
                                .line_height(px(t.xs.line_height))
                                .text_color(c.fg_subtle)
                                .child(web_text(SharedString::from(found))),
                        )
                    }),
            )
            .when(!narrow, |this| this.child(self.location(f, theme).max_w(relative(0.45))));
        div()
            .flex()
            .flex_col()
            .gap(sp(12.))
            .rounded(px(theme.radius.card))
            .bg(c.surface)
            .shadow(elevation_with_ring(theme, 1, c.line_soft))
            .p(sp(if narrow { 14. } else { 16. })) // web: `p-4 @max-[32rem]:p-3.5`
            .child(header)
            .when(narrow, |this| this.child(div().flex().child(self.location(f, theme))))
            .children(excerpt)
            .when_some(f.reasoning.clone(), |this, reasoning| {
                this.child(
                    div()
                        .text_size(px(t.base.size))
                        .line_height(px(19.)) // web: `leading-[19px]`
                        .text_color(c.fg)
                        .child(web_text(inline_text(&reasoning, false, t.base.size, c.fg, theme))),
                )
            })
            .children(fix)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(sp(8.))
                    .children(apply)
                    .child(reply_button)
                    .child(dismiss)
                    .when_some(self.apply_hint.clone().filter(|_| !narrow), |this, hint| {
                        this.child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_right()
                                .text_size(px(t.xs.size))
                                .line_height(px(t.xs.line_height))
                                .text_color(c.fg_subtle)
                                .child(web_text(hint)),
                        )
                    }),
            )
            .when(!replies.is_empty() || reply.is_some(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(sp(10.))
                        .pt(sp(12.))
                        .shadow(vec![hairline(Edge::Top, c.line)])
                        .when(!replies.is_empty(), |this| this.child(thread_messages(&replies, theme)))
                        .children(reply),
                )
            })
    }

    fn others(&mut self, active: &SharedString, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let others: Vec<Finding> = self.findings.iter().filter(|f| f.id != *active).cloned().collect();
        if others.is_empty() {
            return None;
        }
        let narrow = self.narrow;
        let mut files: Vec<&str> = others.iter().map(|f| base_name(&f.file)).collect();
        files.sort_unstable();
        files.dedup();
        let one_file = (files.len() == 1).then(|| files[0].to_owned());
        let closed = others.iter().filter(|f| self.status_of(f).settled()).count();
        let rows: Vec<AnyElement> = others
            .iter()
            .map(|f| {
                let status = self.status_of(f);
                let content: Vec<AnyElement> = if status.settled() {
                    self.settled(f, status, false, cx)
                } else {
                    let theme = cx.theme();
                    let c = &theme.color;
                    let t = &theme.text;
                    vec![
                        div()
                            .flex()
                            .flex_none()
                            .child(severity_badge(f.severity, (!narrow).then_some(72.), theme))
                            .into_any_element(),
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_size(px(t.sm.size))
                            .line_height(px(t.sm.line_height))
                            .text_color(c.fg)
                            .child(web_text(f.title.clone()))
                            .into_any_element(),
                        div()
                            .when(narrow, |d| d.hidden())
                            .flex_none()
                            .font_family(theme.font.mono.clone())
                            .text_size(px(t.xs.size))
                            .line_height(px(t.xs.line_height))
                            .text_color(c.fg_subtle)
                            .child(web_text(SharedString::from(format!("{}:{}", base_name(&f.file), f.line))))
                            .into_any_element(),
                        Icon::new(IconName::ChevronDown).size(sp(14.)).color(c.fg_subtle).into_any_element(),
                    ]
                };
                let theme = cx.theme();
                let c = &theme.color;
                let id = f.id.clone();
                let open = !status.settled();
                div()
                    .id((self.eid(), SharedString::from(format!("other-{}", f.id))))
                    .relative()
                    .flex()
                    .min_h(sp(40.))
                    .items_center()
                    .gap(sp(10.))
                    .pl(sp(if narrow { 14. } else { 16. })) // web: `pl-4 @max-[32rem]:pl-3.5`
                    .pr(sp(12.))
                    .shadow(vec![hairline(Edge::Top, c.line_soft)])
                    .when(open, |d| {
                        let hover = c.hover;
                        d.cursor_pointer()
                            .rounded(px(theme.radius.control))
                            .hover(move |s| s.bg(hover))
                            .on_click(cx.listener(move |this, _, window, cx| this.open(&id, window, cx)))
                    })
                    .children(content)
                    .into_any_element()
            })
            .collect();
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let count = others.len();
        let title = format!(
            "{count} more {}{}",
            if count == 1 { "finding" } else { "findings" },
            one_file.map(|file| format!(" in {file}")).unwrap_or_default()
        );
        Some(
            div()
                .flex()
                .flex_col()
                .rounded(px(theme.radius.card))
                .bg(c.surface)
                .shadow(elevation_with_ring(theme, 1, c.line_soft))
                .py(sp(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(sp(8.))
                        .px(sp(if narrow { 14. } else { 16. })) // web: `px-4 @max-[32rem]:px-3.5`
                        .py(sp(8.))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_size(px(t.sm.size))
                                .line_height(px(t.sm.line_height))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.fg)
                                .child(web_text(SharedString::from(title))),
                        )
                        .when(closed > 0, |this| {
                            this.child(
                                div()
                                    .flex_none()
                                    .text_size(px(t.xs.size))
                                    .line_height(px(t.xs.line_height))
                                    .text_color(c.fg_subtle)
                                    .child(web_text(SharedString::from(format!("{closed} resolved")))),
                            )
                        }),
                )
                .children(rows),
        )
    }
}

/// The 18 px severity badge (`width`: the list's fixed 72 px, centred).
fn severity_badge(severity: FindingSeverity, width: Option<f32>, theme: &Theme) -> gpui::Div {
    let (fill, fg) = severity.badge(theme);
    let t = &theme.text;
    div()
        .flex()
        .flex_none()
        .h(sp(18.)) // web: `h-[18px]`
        .items_center()
        .gap(sp(4.))
        .when_some(width, |d, w| d.w(px(w)).justify_center())
        .rounded_full()
        .bg(fill)
        .px(sp(7.)) // web: `px-[7px]`
        .whitespace_nowrap()
        .text_size(px(t.xs.size))
        .line_height(px(t.xs.line_height))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(Icon::new(severity.icon()).size(sp(11.)))
        .child(web_text(severity.label()))
}

/// A code block's 32 px header on `panel` with its `line-soft` bottom line.
fn block_head(theme: &Theme) -> gpui::Div {
    let c = &theme.color;
    let r = px(theme.radius.card);
    div()
        .flex()
        .h(sp(32.))
        .items_center()
        .gap(sp(8.))
        .pl(sp(12.))
        .pr(sp(6.))
        .rounded_t(r)
        .bg(c.panel)
        .shadow(vec![hairline(Edge::Bottom, c.line_soft)])
        .text_size(px(theme.text.sm.size))
        .line_height(px(theme.text.sm.line_height))
}

/// A code block: `inset` fill, `line-soft` ring, the header, and the body (mono 12/20, narrow 11/18 with a fade at the
/// right edge), scrolling sideways.
fn block(theme: &Theme, head: gpui::Div, id: ElementId, narrow: bool, rows: Vec<AnyElement>) -> gpui::Div {
    let c = &theme.color;
    let (size, line) = if narrow { (theme.text.xs.size, 18.) } else { (theme.text.sm.size, 20.) };
    let fade = narrow.then(|| {
        let g = linear_gradient(90., linear_color_stop(c.inset.opacity(0.), 0.), linear_color_stop(c.inset, 1.));
        div().absolute().top_0().bottom_0().right_0().w(relative(0.15)).bg(g)
    });
    div()
        .flex()
        .flex_col()
        .rounded(px(theme.radius.card))
        .bg(c.inset)
        .shadow(vec![ring(1., c.line_soft)])
        .child(head)
        .child(
            div()
                .relative()
                .child(
                    div()
                        .id(id)
                        .flex()
                        .overflow_x_scroll()
                        .py(sp(6.))
                        .font_family(theme.font.mono.clone())
                        .text_size(px(size))
                        .line_height(px(line))
                        .text_color(c.fg)
                        .child(div().flex().flex_col().flex_none().min_w_full().children(rows)),
                )
                .children(fade),
        )
}

/// A line-number cell: `width` wide, `pad` right, 11 px `fg-subtle` tabular, right-aligned.
fn number(n: Option<u32>, width: f32, pad: f32, theme: &Theme) -> gpui::Div {
    div()
        .w(px(width))
        .flex_none()
        .pr(sp(pad))
        .flex()
        .justify_end()
        .text_size(px(theme.text.xs.size))
        .text_color(theme.color.fg_subtle)
        .font_features(tabular())
        .children(n.map(|n| web_text(SharedString::from(n.to_string()))))
}

/// A line's text and syntax runs; removed lines are struck after their indent. An empty line is one space.
fn code_text(line: &HighlightedLine, strike: bool, mono: &Font, theme: &Theme) -> (SharedString, Vec<TextRun>) {
    let c = &theme.color;
    if line.text.is_empty() {
        let run = TextRun { len: 1, font: mono.clone(), color: c.fg, background_color: None, underline: None, strikethrough: None };
        return (" ".into(), vec![run]);
    }
    let mut runs = code_runs(line, mono, c);
    if strike {
        let indent = line.text.len() - line.text.trim_start().len();
        runs = strike_after(runs, indent, StrikethroughStyle { thickness: px(1.), color: Some(c.danger.opacity(0.6)) });
    }
    (SharedString::from(line.text.to_string()), runs)
}

impl Focusable for ReviewFinding {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ReviewFinding {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.active.is_none() {
            self.active = self.first().map(|f| f.id.clone());
        }
        let probe = width_probe(cx.entity().downgrade(), |this: &mut ReviewFinding, width| {
            let narrow = width < NARROW_BELOW;
            std::mem::replace(&mut this.narrow, narrow) != narrow
        });
        let root = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(sp(12.))
            .font_family(cx.theme().font.sans.clone())
            .track_focus(&self.focus)
            .child(probe);
        let Some(f) = self.active_finding().cloned() else { return root };
        let status = self.status_of(&f);
        let card = if status.settled() {
            let content = self.settled(&f, status, false, cx);
            let theme = cx.theme();
            let c = &theme.color;
            div()
                .flex()
                .min_h(sp(48.))
                .items_center()
                .gap(sp(10.))
                .rounded(px(theme.radius.card))
                .bg(c.surface)
                .shadow(elevation_with_ring(theme, 1, c.line_soft))
                .py(sp(8.))
                .pl(sp(if self.narrow { 14. } else { 16. })) // web: `pl-4 @max-[32rem]:pl-3.5`
                .pr(sp(12.))
                .child(severity_badge(f.severity, None, theme))
                .children(content)
        } else {
            self.card(&f, status, window, cx)
        };
        let others = self.others(&f.id, cx);
        root.child(card).children(others)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fix_rows_number_both_sides() {
        let f = Finding::new("f", FindingSeverity::Major, "t", "a.ts", 40).fix([" a", "+b", "-c", " d"]);
        let rows = fix_rows(&f);
        let numbers: Vec<_> = rows.iter().map(|r| (r.old, r.new)).collect();
        assert_eq!(numbers, vec![(Some(40), Some(40)), (None, Some(41)), (Some(41), None), (Some(42), Some(42))]);
        assert_eq!(rows[1].text, "b");
    }

    #[test]
    fn span_reads_like_the_web() {
        assert_eq!(Finding::new("f", FindingSeverity::Nit, "t", "a.ts", 43).end_line(45).span(), "43–45");
        assert_eq!(Finding::new("f", FindingSeverity::Nit, "t", "a.ts", 43).end_line(43).span(), "43");
    }
}
