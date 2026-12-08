//! `PermissionPrompt` (web `ai/PermissionPrompt.tsx`, GPUIX `ai/PermissionPrompt.tsx`): the approval tray for one
//! risky action. While pending it owns Escape (Deny), Enter (Allow once) and Cmd/Ctrl+Enter (Always allow) for
//! focus inside it; Deny opens a note field so the agent learns what to do instead. A decision collapses it to a
//! receipt.
//!
//! Web: `hz-tray rounded-hz-card p-4.5 gap-3`, pending adds the AI gradient ring. Header: shield (18, `ai-2`), title
//! `text-hz-md font-medium`, risk badge (sm: low success, medium warning, high danger). Description `text-hz-base
//! fg-muted`. The action: caps tool name + summary, the command in a well (`$` prompt, mono sm; a long command wraps
//! and the well grows, where the web's `whitespace-pre overflow-x-auto` scrolls it sideways), file chips (22 px,
//! `rounded-hz-chip bg-hz-hover-2 px-2 mono xs fg-muted`). Buttons right-aligned with key hints: Deny (secondary,
//! Esc), Allow once (secondary, ⏎), Always allow (accent, secondary for high risk, ⌘⏎). The receipt: a status icon
//! (check / shield-check in success, ban neutral), the decision, the command (mono sm muted, truncating) and the
//! denial note.
//!
//! **Stateful** (an entity): it owns the local decision, the note field (a core `TextField`) and the open state.
//! Controlled with [`PermissionPrompt::set_decided`]; [`PermissionPrompt::on_decision`] is called once per decision.
//! Keys inside the note: Enter or Cmd+Enter sends the denial (never a grant), Escape sends it too. Not ported: the
//! receipt's `hz-animate-fade-in`.

use horizon_core::sp;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement, KeyDownEvent,
    ParentElement, Render, SharedString, Styled, Window, div, prelude::*, px,
};
use horizon_chat::look::ai_ring_layers;
use horizon_core::components::text::{exact_line_with, web_text};
use horizon_core::components::{Badge, BadgeSize, Button, ButtonVariant, Icon, IconName, Kbd, Text, TextSize};
use horizon_core::infra::field::{FieldSize, TextField, TextFieldEvent};
use horizon_core::{ActiveTheme, Size, Surface, Tone};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PermissionDecision {
    AllowOnce,
    AllowAlways,
    Deny,
}

impl PermissionDecision {
    /// Web `RECEIPT[d].text`.
    pub fn label(self) -> &'static str {
        match self {
            PermissionDecision::AllowOnce => "Allowed once",
            PermissionDecision::AllowAlways => "Always allowed",
            PermissionDecision::Deny => "Denied",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Risk {
    #[default]
    Low,
    Medium,
    High,
}

impl Risk {
    fn tone(self) -> Tone {
        match self {
            Risk::Low => Tone::Success,
            Risk::Medium => Tone::Warning,
            Risk::High => Tone::Danger,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Risk::Low => "Low risk",
            Risk::Medium => "Medium risk",
            Risk::High => "High risk",
        }
    }
}

/// The action asking for permission (web `PermissionAction`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PermissionAction {
    pub tool: SharedString,
    pub summary: SharedString,
    pub command: Option<SharedString>,
    pub files: Vec<SharedString>,
    pub risk: Risk,
}

impl PermissionAction {
    pub fn new(tool: impl Into<SharedString>, summary: impl Into<SharedString>) -> Self {
        PermissionAction { tool: tool.into(), summary: summary.into(), ..Default::default() }
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn files(mut self, files: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.files = files.into_iter().map(Into::into).collect();
        self
    }

    pub fn risk(mut self, risk: Risk) -> Self {
        self.risk = risk;
        self
    }
}

type DecisionHandler = Rc<dyn Fn(PermissionDecision, Option<&SharedString>, &mut Window, &mut App) + 'static>;

pub struct PermissionPrompt {
    id: SharedString,
    assistant_name: SharedString,
    title: Option<SharedString>,
    description: Option<SharedString>,
    action: PermissionAction,
    /// Controlled outcome (and its note); `None` = pending unless decided locally.
    decided: Option<(PermissionDecision, Option<SharedString>)>,
    local: Option<(PermissionDecision, Option<SharedString>)>,
    note_open: bool,
    note: Option<Entity<TextField>>,
    focus: FocusHandle,
    on_decision: Option<DecisionHandler>,
}

impl PermissionPrompt {
    pub fn new(id: impl Into<SharedString>, action: PermissionAction, cx: &mut Context<Self>) -> Self {
        PermissionPrompt {
            id: id.into(),
            assistant_name: "Apollo".into(),
            title: None,
            description: None,
            action,
            decided: None,
            local: None,
            note_open: false,
            note: None,
            focus: cx.focus_handle(),
            on_decision: None,
        }
    }

    /// The note field, created the first time the note opens (its placeholder names the assistant).
    fn note(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextField> {
        if let Some(note) = &self.note {
            return note.clone();
        }
        let (id, placeholder) =
            (format!("{}-note", self.id), format!("Tell {} what to do instead", self.assistant_name));
        let note = cx.new(|cx| TextField::new(SharedString::from(id), window, cx).size(FieldSize::Sm).placeholder(placeholder));
        cx.subscribe_in(&note, window, |prompt, _, event: &TextFieldEvent, window, cx| {
            if let TextFieldEvent::Submit(_) = event {
                prompt.submit_deny(window, cx);
            }
        })
        .detach();
        self.note = Some(note.clone());
        note
    }

    /// The assistant's display name in the default title and the note placeholder. Default "Apollo".
    pub fn assistant_name(mut self, name: impl Into<SharedString>) -> Self {
        self.assistant_name = name.into();
        self
    }

    /// Default "<assistant> wants to run a command".
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Starts with the denial note field open (docs, mocks); it does not take focus.
    pub fn default_note_open(mut self, open: bool) -> Self {
        self.note_open = open;
        self
    }

    /// Controls the outcome (with the note shown on a denial's receipt).
    pub fn decided(mut self, decision: PermissionDecision, note: Option<SharedString>) -> Self {
        self.decided = Some((decision, note));
        self
    }

    /// Called once with each decision; the note comes only from a denial.
    pub fn on_decision(
        mut self,
        handler: impl Fn(PermissionDecision, Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decision = Some(Rc::new(handler));
        self
    }

    pub fn set_decided(&mut self, decided: Option<(PermissionDecision, Option<SharedString>)>, cx: &mut Context<Self>) {
        self.decided = decided;
        cx.notify();
    }

    /// The outcome now (controlled, else local).
    pub fn decision(&self) -> Option<PermissionDecision> {
        self.decided.as_ref().or(self.local.as_ref()).map(|(d, _)| *d)
    }

    pub fn is_note_open(&self) -> bool {
        self.note_open
    }

    pub fn decide(&mut self, decision: PermissionDecision, note: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        if self.decision().is_some() {
            return;
        }
        // The buttons unmount: if focus was inside, it lands on the receipt (the root) instead of dropping.
        if self.focus.contains_focused(window, cx) || self.note_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        self.local = Some((decision, note.clone()));
        self.note_open = false;
        cx.notify();
        if let Some(handler) = self.on_decision.clone() {
            handler(decision, note.as_ref(), window, cx);
        }
    }

    fn note_focused(&self, window: &Window, cx: &App) -> bool {
        self.note.as_ref().is_some_and(|note| note.read(cx).is_focused(window, cx))
    }

    fn start_deny(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.note_open = true;
        let note = self.note(window, cx);
        note.update(cx, |field, cx| field.focus(window, cx));
        cx.notify();
    }

    fn submit_deny(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let note = self.note.as_ref().map(|note| note.read(cx).value()).unwrap_or_default();
        let note = note.trim();
        let note = (!note.is_empty()).then(|| SharedString::from(note.to_string()));
        self.decide(PermissionDecision::Deny, note, window, cx);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.decision().is_some() {
            return;
        }
        let k = &event.keystroke;
        let in_note = self.note_focused(window, cx);
        match k.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                if self.note_open { self.submit_deny(window, cx) } else { self.start_deny(window, cx) }
            }
            "enter" if k.modifiers.platform || k.modifiers.control => {
                cx.stop_propagation();
                if in_note { self.submit_deny(window, cx) } else { self.decide(PermissionDecision::AllowAlways, None, window, cx) }
            }
            // Plain Enter on the tray itself (not a button: GPUI clicks those, not in the note: it submits).
            "enter" if !k.modifiers.alt && !k.modifiers.shift && self.focus.is_focused(window) => {
                cx.stop_propagation();
                self.decide(PermissionDecision::AllowOnce, None, window, cx);
            }
            _ => {}
        }
    }

    fn receipt(&self, decision: PermissionDecision, note: Option<SharedString>, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let success = Tone::Success.colors(theme).fg;
        let icon = match decision {
            PermissionDecision::AllowOnce => Icon::new(IconName::Check).size(sp(16.)).color(success),
            PermissionDecision::AllowAlways => Icon::new(IconName::ShieldCheck).size(sp(16.)).color(success),
            PermissionDecision::Deny => Icon::new(IconName::Ban).size(sp(16.)).color(Tone::Neutral.colors(theme).fg),
        };
        div()
            .flex()
            .min_h(sp(24.))
            .items_center()
            .gap(sp(8.))
            .text_size(px(t.base.size))
            .line_height(px(t.base.line_height))
            .child(icon)
            .child(div().flex_none().font_weight(FontWeight::MEDIUM).text_color(c.fg).child(web_text(decision.label())))
            .when_some(self.action.command.clone(), |this, command| {
                this.child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .font_family(theme.font.mono.clone())
                        .text_size(px(t.sm.size))
                        .line_height(px(t.sm.line_height))
                        .text_color(c.fg_muted)
                        .child(web_text(command)),
                )
            })
            .when_some(note, |this, note| {
                this.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(t.sm.size))
                        .line_height(px(t.sm.line_height))
                        .text_color(c.fg_muted)
                        .child(web_text(note)),
                )
            })
            .into_any_element()
    }
}

impl Focusable for PermissionPrompt {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A key hint inside a button (web `hint`).
fn hint(key: &'static str) -> Kbd {
    Kbd::new([key])
}

impl Render for PermissionPrompt {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let outcome = self.decided.clone().or_else(|| self.local.clone());
        let pending = outcome.is_none();
        let note_field = (pending && self.note_open).then(|| self.note(window, cx));
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let radius = theme.radius.card;
        let tray = theme.depth.tray.clone();
        let tray_fill = tray.face.background().unwrap_or_else(|| c.surface.into());

        let content: Vec<AnyElement> = match outcome {
            Some((decision, note)) => vec![self.receipt(decision, note, cx)],
            None => {
                let a = &self.action;
                let title = self
                    .title
                    .clone()
                    .unwrap_or_else(|| format!("{} wants to run a command", self.assistant_name).into());
                let mut out: Vec<AnyElement> = Vec::new();
                out.push(
                    div()
                        .flex()
                        .items_start()
                        .gap(sp(8.))
                        .child(div().mt(sp(2.)).flex_none().child(Icon::new(IconName::Shield).size(sp(18.)).color(c.ai_2)))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .text_size(px(t.md.size))
                                .line_height(px(t.md.line_height))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.fg)
                                .child(web_text(title)),
                        )
                        .child(div().flex_none().child(Badge::new(a.risk.label()).tone(a.risk.tone()).size(BadgeSize::Sm)))
                        .into_any_element(),
                );
                // The web always draws the description's div: empty, it is 0 tall but still takes the tray's gap.
                out.push(
                    div()
                        .text_size(px(t.base.size))
                        .line_height(px(t.base.line_height))
                        .text_color(c.fg_muted)
                        .children(self.description.clone().map(web_text))
                        .into_any_element(),
                );
                // A long summary wraps beside the tool name, which stays centred on its first line.
                let mut action = div().flex().flex_col().gap(sp(6.)).child(
                    div()
                        .flex()
                        .items_start()
                        .text_size(px(t.base.size))
                        .line_height(px(t.base.line_height))
                        .text_color(c.fg)
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .h(px(t.base.line_height))
                                .mr(sp(8.))
                                .child(Text::new(a.tool.clone()).size(TextSize::Xs).caps().tracking(0.12).color(c.fg_subtle)),
                        )
                        .child(
                            div()
                                .debug_selector(|| "permission-summary".into())
                                .flex_1()
                                .min_w_0()
                                .child(web_text(a.summary.clone())),
                        ),
                );
                if let Some(command) = a.command.clone() {
                    // The `$` at its exact advance (GPUI ceils text widths: 8 for the 7.2px glyph would push the
                    // command right of the web's). The command wraps inside the well (the tray grows), so a long one
                    // is never cut off; the `$` stays on its first line.
                    let sign = exact_line_with("$".into(), t.sm.size, Some(theme.font.mono.clone()), None, window);
                    action = action.child(
                        div()
                            .flex()
                            .items_start()
                            .gap(sp(8.))
                            .rounded(px(theme.radius.field))
                            .bg(c.well)
                            .shadow(theme.depth.well.box_shadows())
                            .px(sp(12.))
                            .py(sp(8.))
                            .font_family(theme.font.mono.clone())
                            .text_size(px(t.sm.size))
                            .line_height(px(t.sm.line_height))
                            .child(sign.flex_none().text_color(c.fg_subtle))
                            .child(
                                div()
                                    .debug_selector(|| "permission-command".into())
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(c.fg)
                                    .child(web_text(command)),
                            ),
                    );
                }
                if !a.files.is_empty() {
                    // Exact (fractional) chip widths: GPUI ceils text widths and a row of chips would drift.
                    let mono = theme.font.mono.clone();
                    let chip_text: Vec<_> = a
                        .files
                        .iter()
                        .map(|f| exact_line_with(f.clone(), t.xs.size, Some(mono.clone()), None, window))
                        .collect();
                    action = action.child(div().flex().flex_wrap().gap(sp(6.)).children(chip_text.into_iter().map(|f| {
                        div()
                            .flex()
                            .h(sp(22.))
                            .items_center()
                            .rounded(px(theme.radius.chip))
                            .bg(c.hover_2)
                            .px(sp(8.))
                            .font_family(theme.font.mono.clone())
                            .text_size(px(t.xs.size))
                            .line_height(px(t.xs.line_height))
                            .text_color(c.fg_muted)
                            .child(f)
                    })));
                }
                out.push(action.into_any_element());
                if let Some(note_field) = note_field {
                    out.push(
                        div()
                            .flex()
                            .items_center()
                            .gap(sp(8.))
                            .child(div().flex_1().min_w_0().child(note_field))
                            .child(
                                Button::new(SharedString::from(format!("{}-send", self.id)), "Send")
                                    .size(Size::Sm)
                                    .on_click(cx.listener(|p, _, window, cx| p.submit_deny(window, cx))),
                            )
                            .into_any_element(),
                    );
                }
                let always = if a.risk == Risk::High { ButtonVariant::Secondary } else { ButtonVariant::Accent };
                out.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap(sp(8.))
                        .child(
                            Button::new(SharedString::from(format!("{}-deny", self.id)), "Deny")
                                .trailing_element(hint("Esc"))
                                .on_click(cx.listener(|p, _, window, cx| p.start_deny(window, cx))),
                        )
                        .child(
                            Button::new(SharedString::from(format!("{}-once", self.id)), "Allow once")
                                .trailing_element(hint("⏎"))
                                .on_click(cx.listener(|p, _, window, cx| {
                                    p.decide(PermissionDecision::AllowOnce, None, window, cx)
                                })),
                        )
                        .child(
                            Button::new(SharedString::from(format!("{}-always", self.id)), "Always allow")
                                .variant(always)
                                .trailing_element(hint("⌘⏎"))
                                .on_click(cx.listener(|p, _, window, cx| {
                                    p.decide(PermissionDecision::AllowAlways, None, window, cx)
                                })),
                        )
                        .into_any_element(),
                );
                out
            }
        };

        let base = div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            // web: p-4.5
            .p(sp(18.))
            .font_family(theme.font.sans.clone())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key));
        let mut surface = Surface::on(base, tray, radius);
        if pending {
            surface = surface.children(ai_ring_layers(radius, tray_fill, theme));
        }
        // Content above the ring layers.
        surface.child(div().relative().flex().flex_col().gap(sp(12.)).children(content))
    }
}
