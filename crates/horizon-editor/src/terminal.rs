//! `Terminal` (web `shell/Terminal.tsx`; GPUIX `shell/Terminal.tsx`): a terminal pane with styled output lines, prompt
//! lines with the working directory, an optional live input line and a sessions strip.
//!
//! Web look: root `flex flex-col bg-hz-inset font-hz-mono text-hz-sm text-hz-fg`; the log `overflow-auto px-3 py-2`;
//! lines `flex min-h-4 gap-2 whitespace-pre-wrap break-words leading-5` in the line tone (`default` fg, `muted`
//! fg-muted, the others `TONE_FG`), segments in their own tone (else the line's) and bold as semibold; prompt lines
//! start with the prompt glyph (`fg-muted`) and the cwd (`accent-fg`). The input line: `flex items-center gap-2
//! leading-5`, the prompt, then a `relative min-w-0 flex-1 overflow-hidden rounded-hz-chip hz-focus-ring` box with the
//! field (`h-5 pr-[1ch] text-hz-sm caret-transparent`) and a block caret `top-0.5 h-4 w-[1ch]` at the caret column:
//! solid `fg/70` when focused, a 1px `fg-muted` outline otherwise, blinking (`hz-animate-caret`) while focused. The
//! focus ring shows whenever the field is focused (`data-hz-focused`). Sessions: underline `Tabs` (`sm`), the active
//! one holds the output.
//!
//! **Performance.** The output is a `list()` (lines wrap, so heights vary): a 10,000-line log builds only the lines
//! in view, each one `StyledText` with a run per segment. Initial output (`lines` / `ansi` / `set_lines`) shows from
//! the top, as on the web. New output is appended with [`Terminal::push_lines`] / [`Terminal::push_ansi`] (a
//! streaming [`AnsiParser`] keeps SGR state across chunks), which splices only the new rows into the list; from the
//! first push on the list follows the tail while the reader is at the bottom (`FollowMode::Tail`) and stays put once
//! they scroll up. The caret blinks by timer in its own cached view, only while the input is focused, so an idle
//! terminal draws 0 frames.
//!
//! Editing is gpui-base's `InputState` (IME, selection, undo, clipboard), painted transparent-caret; Enter submits a
//! non-empty trimmed command: it is appended as a prompt line, the field clears, `on_command` runs and
//! [`TerminalEvent::Command`] is emitted.

use horizon_core::sp;
use crate::ansi::{AnsiParser, TerminalLine, TerminalTone, parse_ansi};
use crate::blink::{CaretLook, caret};
use gpui::{
    AnyElement, App, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, Font, FontWeight, FollowMode, Hsla,
    IntoElement, ListAlignment, ListState, ParentElement, Render, SharedString, StyleRefinement, Styled, StyledText,
    Subscription, TextRun, Window, div, font, list, prelude::*, px,
};
use gpui_base::input::{Input, InputEditorStyle, InputEvent, InputState};
use horizon_core::components::text::{exact_line_with, web_text};
use horizon_core::{ActiveTheme, Colors, ControlState, Theme, Tone, interaction};
use horizon_navigation::{TabItem, TabPanel, Tabs, TabsSize, TabsVariant};
use std::rc::Rc;

/// Web `LINE_H`: `leading-5`.
const LINE_H: f32 = 20.;
/// Lines `min-h-4`: an empty line is this tall.
const MIN_LINE_H: f32 = 16.;
/// Log `px-3 py-2`.
const PAD_X: f32 = 12.;
const PAD_Y: f32 = 8.;
/// Row `gap-2`.
const GAP: f32 = 8.;

/// Events for `cx.subscribe`, at the same moments as the callbacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalEvent {
    /// A command was submitted from the input line (trimmed, non-empty).
    Command(SharedString),
    /// The user selected another session tab.
    ActiveTabChange(usize),
}

pub struct Terminal {
    id: ElementId,
    lines: Vec<TerminalLine>,
    parser: AnsiParser,
    prompt: SharedString,
    cwd: Option<SharedString>,
    input_enabled: bool,
    input: Option<Entity<InputState>>,
    _input_subscriptions: Vec<Subscription>,
    on_command: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App)>>,
    tabs: Vec<SharedString>,
    active_tab: usize,
    controlled_tab: bool,
    on_active_tab_change: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
    state: Option<ControlState>,
    corner_radius: f32,
    /// The editor colours applied to the input, per theme.
    styled_for: Option<(horizon_core::ThemeName, bool)>,
    list: ListState,
    /// Output has been pushed since the last full replace: the list follows the tail (while at the bottom).
    streaming: bool,
}

impl EventEmitter<TerminalEvent> for Terminal {}

impl Terminal {
    pub fn new(id: impl Into<ElementId>, _cx: &mut Context<Self>) -> Self {
        let list = ListState::new(0, ListAlignment::Top, px(400.));
        list.set_follow_mode(FollowMode::Normal);
        Terminal {
            id: id.into(),
            lines: Vec::new(),
            parser: AnsiParser::new(),
            prompt: "\u{276F}".into(),
            cwd: None,
            input_enabled: false,
            input: None,
            _input_subscriptions: Vec::new(),
            on_command: None,
            tabs: Vec::new(),
            active_tab: 0,
            controlled_tab: false,
            on_active_tab_change: None,
            state: None,
            corner_radius: 0.,
            styled_for: None,
            list,
            streaming: false,
        }
    }

    // --- builders (props) ----------------------------------------------------------------------------------------

    /// Output lines (web `lines`).
    pub fn lines(mut self, lines: impl IntoIterator<Item = TerminalLine>) -> Self {
        self.lines = lines.into_iter().collect();
        self.reset_rows();
        self
    }

    /// Raw output with SGR colour codes, parsed by [`parse_ansi`] (web `ansi`; wins over `lines`).
    pub fn ansi(mut self, ansi: &str) -> Self {
        self.lines = parse_ansi(ansi);
        self.reset_rows();
        self
    }

    /// Prompt glyph (default "❯").
    pub fn prompt(mut self, prompt: impl Into<SharedString>) -> Self {
        self.prompt = prompt.into();
        self
    }

    /// Working directory shown on prompt lines.
    pub fn cwd(mut self, cwd: impl Into<SharedString>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    /// Adds a live input line; Enter submits.
    pub fn input(mut self, input: bool) -> Self {
        self.input_enabled = input;
        self.reset_rows();
        self
    }

    pub fn on_command(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_command = Some(Rc::new(handler));
        self
    }

    /// Session tabs (display and selection only; identified by index, so two sessions may share a name).
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.tabs = tabs.into_iter().map(Into::into).collect();
        self
    }

    /// Controlled selected tab; pair with `on_active_tab_change` and [`Terminal::set_active_tab`].
    pub fn active_tab(mut self, index: usize) -> Self {
        self.active_tab = index;
        self.controlled_tab = true;
        self
    }

    /// Initially selected tab when uncontrolled.
    pub fn default_active_tab(mut self, index: usize) -> Self {
        self.active_tab = index;
        self.controlled_tab = false;
        self
    }

    pub fn on_active_tab_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_active_tab_change = Some(Rc::new(handler));
        self
    }

    /// Static look for docs and mocks: `Focused` renders the focused input (ring, solid caret) without focus.
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Rounds the terminal's own background: GPUI clips children to rectangles, so inside a rounded container (the
    /// web `rounded-hz-tray overflow-hidden` panel) pass the container's radius.
    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = radius;
        self
    }

    // --- state ---------------------------------------------------------------------------------------------------

    /// Every line shown (output, then submitted commands).
    pub fn output(&self) -> &[TerminalLine] {
        &self.lines
    }

    pub fn active(&self) -> usize {
        self.active_tab
    }

    /// The input's editing state (`None` until the first render with `input(true)`).
    pub fn input_state(&self) -> Option<&Entity<InputState>> {
        self.input.as_ref()
    }

    /// Appends lines; only the new rows are added to the list (it follows them while at the bottom).
    pub fn push_lines(&mut self, lines: impl IntoIterator<Item = TerminalLine>, cx: &mut Context<Self>) {
        let start = self.lines.len();
        self.lines.extend(lines);
        let added = self.lines.len() - start;
        if added > 0 {
            self.list.splice(start..start, added);
            // Streaming starts: jump to the new output once, then follow it while the reader stays at the bottom.
            if !self.list.is_following_tail() && !self.streaming {
                self.streaming = true;
                self.list.set_follow_mode(FollowMode::Tail);
            }
            cx.notify();
        }
    }

    /// Appends raw ANSI output. Complete lines appear now; text after the last newline waits for the next chunk (or
    /// [`Terminal::flush_ansi`]). SGR state carries across chunks.
    pub fn push_ansi(&mut self, chunk: &str, cx: &mut Context<Self>) {
        let lines = self.parser.feed(chunk);
        self.push_lines(lines, cx);
    }

    /// Shows a pending unterminated ANSI line.
    pub fn flush_ansi(&mut self, cx: &mut Context<Self>) {
        if let Some(line) = self.parser.finish() {
            self.push_lines([line], cx);
        }
    }

    pub fn set_lines(&mut self, lines: Vec<TerminalLine>, cx: &mut Context<Self>) {
        self.lines = lines;
        self.reset_rows();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.lines.clear();
        self.parser = AnsiParser::new();
        self.reset_rows();
        cx.notify();
    }

    pub fn set_active_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.active_tab != index {
            self.active_tab = index;
            cx.notify();
        }
    }

    pub fn set_cwd(&mut self, cwd: Option<SharedString>, cx: &mut Context<Self>) {
        self.cwd = cwd;
        cx.notify();
    }

    /// Submits `command` as if typed and entered.
    pub fn submit(&mut self, command: &str, window: &mut Window, cx: &mut Context<Self>) {
        let command = command.trim();
        if command.is_empty() {
            return;
        }
        let command = SharedString::from(command.to_owned());
        self.push_lines([TerminalLine::command(command.clone())], cx);
        self.list.scroll_to_end();
        if let Some(handler) = self.on_command.clone() {
            handler(&command, window, cx);
        }
        cx.emit(TerminalEvent::Command(command));
    }

    fn row_count(&self) -> usize {
        self.lines.len() + usize::from(self.input_enabled)
    }

    fn reset_rows(&mut self) {
        self.list.reset(self.row_count());
        self.list.set_follow_mode(FollowMode::Normal);
        self.streaming = false;
    }

    fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index == self.active_tab {
            return;
        }
        if !self.controlled_tab {
            self.active_tab = index;
            cx.notify();
        }
        if let Some(handler) = self.on_active_tab_change.clone() {
            handler(index, window, cx);
        }
        cx.emit(TerminalEvent::ActiveTabChange(index));
    }

    /// Creates the input state on first use (it needs a window) and projects the theme onto it once per theme.
    fn sync_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.input_enabled {
            return;
        }
        let input = match &self.input {
            Some(input) => input.clone(),
            None => {
                let input = cx.new(|cx| InputState::new(window, cx));
                self._input_subscriptions = vec![
                    cx.subscribe_in(&input, window, Self::on_input_event),
                    // Caret moves without a change (arrows, clicks) re-place the block caret.
                    cx.observe(&input, |_, _, cx| cx.notify()),
                ];
                self.input = Some(input.clone());
                input
            }
        };
        let theme = cx.theme();
        let key = (theme.name, theme.glass);
        if self.styled_for != Some(key) {
            let style = InputEditorStyle {
                foreground: theme.color.fg,
                muted_foreground: theme.color.fg_subtle,
                selection: theme.color.selection_text,
                caret: gpui::transparent_black(),
                ..InputEditorStyle::default()
            };
            self.styled_for = Some(key);
            input.update(cx, |input, _| input.set_editor_style(style));
        }
    }

    fn on_input_event(&mut self, input: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::PressEnter { .. } => {
                let value = input.read(cx).value();
                if value.trim().is_empty() {
                    return;
                }
                input.update(cx, |input, cx| input.set_value("", window, cx));
                self.submit(&value, window, cx);
            }
            InputEvent::Focus | InputEvent::Blur | InputEvent::Change => cx.notify(),
        }
    }

    fn look(&self, cx: &App) -> Look {
        let theme = cx.theme();
        let mono = font(theme.font.mono.clone());
        Look {
            bold: Font { weight: FontWeight::SEMIBOLD, ..mono.clone() },
            mono,
            size: theme.text.sm.size,
            tones: TerminalTone::ALL.map(|t| tone_color(theme, t)),
            c: theme.color,
            chip: theme.radius.chip,
        }
    }

    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let look = self.look(cx);
        let last = ix + 1 == self.row_count();
        let row = match self.lines.get(ix) {
            Some(line) => self.output_row(line, &look, window),
            None => self.input_row(&look, window, cx),
        };
        div()
            .when(ix == 0, |d| d.debug_selector(|| "terminal-head".into()))
            .when(last, |d| d.debug_selector(|| "terminal-tail".into()))
            .px(sp(PAD_X))
            .when(ix == 0, |d| d.pt(sp(PAD_Y)))
            .when(last, |d| d.pb(sp(PAD_Y)))
            .child(row)
            .into_any_element()
    }

    /// The prompt glyph and cwd at their exact advance (GPUI ceils text widths; the web keeps the fraction, and the
    /// input's block caret sits right after them).
    fn prompt_elements(&self, look: &Look, window: &mut Window) -> impl Iterator<Item = AnyElement> + use<> {
        let family = Some(look.mono.family.clone());
        let glyph = exact_line_with(self.prompt.clone(), look.size, family.clone(), None, window)
            .flex_none()
            .text_color(look.c.fg_muted)
            .into_any_element();
        let cwd = self.cwd.clone().map(|cwd| {
            exact_line_with(cwd, look.size, family, None, window).flex_none().text_color(look.c.accent_fg).into_any_element()
        });
        std::iter::once(glyph).chain(cwd)
    }

    fn output_row(&self, line: &TerminalLine, look: &Look, window: &mut Window) -> AnyElement {
        let fg = look.tone(line.tone.unwrap_or_default());
        let mut row = div().flex().flex_row().gap(sp(GAP)).min_h(px(MIN_LINE_H)).text_color(fg);
        if line.prompt {
            row = row.children(self.prompt_elements(look, window));
        }
        if line.text.is_empty() {
            return row.into_any_element();
        }
        let text = if line.segments.is_empty() {
            StyledText::new(line.text.clone())
        } else {
            let runs = line
                .segments
                .iter()
                .map(|s| TextRun {
                    len: (s.end - s.start) as usize,
                    font: if s.bold { look.bold.clone() } else { look.mono.clone() },
                    color: look.tone(s.tone.or(line.tone).unwrap_or_default()),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                })
                .collect();
            StyledText::new(line.text.clone()).with_runs(runs)
        };
        // `-mr-[1ch]`: GPUI's wrapper counts the space before a break against the width, CSS hangs it.
        row.child(div().flex_1().min_w_0().mr(sp(-look.size * 0.6)).child(web_text(text))).into_any_element()
    }

    fn input_row(&self, look: &Look, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(input) = self.input.clone() else { return div().h(px(LINE_H)).into_any_element() };
        let state = input.read(cx);
        let focused = state.focus_handle(cx).is_focused(window);
        let value = state.value();
        let column = value.get(..state.cursor()).map_or(0, |v| v.chars().count());
        let shown_focused = focused || self.state == Some(ControlState::Focused);
        let ch = look.size * 0.6;
        let c = look.c;
        let caret_look = if shown_focused { CaretLook::Fill(c.fg.opacity(0.7)) } else { CaretLook::Outline(c.fg_muted) };
        let block = caret(
            (self.id.clone(), "caret"),
            caret_look,
            0.,
            focused,
            StyleRefinement::default().absolute().top(px(2.)).left(px(column as f32 * ch)).w(px(ch)).h(sp(16.)),
            window,
            cx,
        );
        let field = div()
            .debug_selector(|| "terminal-input".into())
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(LINE_H))
            .rounded(px(look.chip))
            .child(div().size_full().pr(sp(ch)).overflow_hidden().child(Input::new(&input)))
            .child(block)
            .when(shown_focused, |f| f.child(interaction::focus_ring(look.chip, c.focus_ring)));
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(sp(GAP))
            .h(px(LINE_H))
            .children(self.prompt_elements(look, window))
            .child(field)
            .into_any_element()
    }
}

/// Theme values rows need, resolved once per row.
struct Look {
    mono: Font,
    bold: Font,
    size: f32,
    tones: [Hsla; 7],
    c: Colors,
    chip: f32,
}

impl Look {
    fn tone(&self, tone: TerminalTone) -> Hsla {
        self.tones[tone as usize]
    }
}

impl TerminalTone {
    pub const ALL: [TerminalTone; 7] = [
        TerminalTone::Default,
        TerminalTone::Muted,
        TerminalTone::Success,
        TerminalTone::Warning,
        TerminalTone::Danger,
        TerminalTone::Info,
        TerminalTone::Accent,
    ];
}

/// Web `TONE`: default `fg`, muted `fg-muted`, the others `TONE_FG`.
pub fn tone_color(theme: &Theme, tone: TerminalTone) -> Hsla {
    let fg = |t: Tone| t.colors(theme).fg;
    match tone {
        TerminalTone::Default => theme.color.fg,
        TerminalTone::Muted => theme.color.fg_muted,
        TerminalTone::Success => fg(Tone::Success),
        TerminalTone::Warning => fg(Tone::Warning),
        TerminalTone::Danger => fg(Tone::Danger),
        TerminalTone::Info => fg(Tone::Info),
        TerminalTone::Accent => fg(Tone::Accent),
    }
}

impl Focusable for Terminal {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.input {
            Some(input) => input.read(cx).focus_handle(cx),
            None => cx.focus_handle(),
        }
    }
}

impl Render for Terminal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_input(window, cx);
        let theme = cx.theme();
        let (inset, fg, mono, sm) = (theme.color.inset, theme.color.fg, theme.font.mono.clone(), theme.text.sm.size);
        let body = div()
            .flex_1()
            .min_h_0()
            .size_full()
            .child(list(self.list.clone(), cx.processor(Self::render_row)).size_full());
        let root = div()
            .id(self.id.clone())
            .size_full()
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .min_h_0()
            .bg(inset)
            .rounded(px(self.corner_radius))
            .font_family(mono)
            .text_size(px(sm))
            .line_height(px(LINE_H))
            .text_color(fg);
        if self.tabs.is_empty() {
            return root.child(body);
        }
        let this = cx.entity().downgrade();
        let active = self.active_tab;
        let mut body = Some(body);
        let tabs = Tabs::new((self.id.clone(), "sessions"))
            .variant(TabsVariant::Underline)
            .size(TabsSize::Sm)
            .aria_label("Terminal sessions")
            .items(self.tabs.iter().enumerate().map(|(i, label)| TabItem::new(SharedString::from(i.to_string()), label.clone())))
            .value(SharedString::from(active.to_string()))
            .on_value_change(move |value, window, cx| {
                if let (Some(this), Ok(index)) = (this.upgrade(), value.parse::<usize>()) {
                    this.update(cx, |this, cx| this.select_tab(index, window, cx));
                }
            })
            .panels((0..self.tabs.len()).map(|i| {
                let panel = TabPanel::new(SharedString::from(i.to_string()))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .rounded_none()
                    .text_size(px(sm))
                    .line_height(px(LINE_H))
                    .text_color(fg);
                // Only the active session holds the output (web: display and selection only).
                match (i == active).then(|| body.take()).flatten() {
                    Some(body) => panel.child(body),
                    None => panel,
                }
            }));
        root.child(tabs.flex_1().min_h_0().gap_0())
    }
}
