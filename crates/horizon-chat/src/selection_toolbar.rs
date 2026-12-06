//! `SelectionToolbar` (web `ai/SelectionToolbar.tsx`; GPUIX `ai/SelectionToolbar.tsx`): the floating actions over a
//! text selection, a "Describe edits" prompt and keycap actions (AI actions carry the Sparkle), above or below the
//! highlighted text.
//!
//! Web look: `inline-flex max-w-full flex-col items-center gap-2`. The bar is the tray (`hz-tray h-12 rounded-full
//! pl-4 pr-1.5 gap-1.5`); "Describe edits" is `h-8 gap-2 rounded-full pr-2 text-hz-sm text-hz-fg-muted
//! hover:text-hz-fg` with a 14px `fg-subtle` pen; actions are small secondary buttons with a `Kbd` for their
//! shortcut. The selected text: `rounded-hz-chip bg-hz-selected px-1 font-hz-mono text-hz-base text-hz-fg`.
//!
//! Keyboard (web `useRoving`, horizontal): the bar is one tab stop; Left / Right move between the items (clamped),
//! Home / End jump to the ends, Enter / Space run the current item. The bar keeps focus and paints the current item's
//! focus ring (the repo's list pattern: items are not tab stops), so one focus handle serves every item.

use horizon_core::sp;
use gpui::{
    App, ClickEvent, ElementId, Entity, IntoElement, KeyBinding, ParentElement, Refineable, RenderOnce, Role,
    SharedString, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use horizon_core::components::text::{exact_line_with, web_text};
use horizon_core::components::{Button, ButtonVariant, Icon, IconName, Kbd};
use horizon_core::interaction::ControlState;
use horizon_core::{ActiveTheme, Size, Surface, interaction};
use std::rc::Rc;

/// One toolbar action (web `SelectionToolbarAction`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectionToolbarAction {
    pub id: SharedString,
    pub label: SharedString,
    /// Icon before the label of a non-AI action.
    pub icon: Option<IconName>,
    /// Glyph string, e.g. "⌘L": leading modifier glyphs become keycaps of their own, the rest is one key.
    pub shortcut: Option<SharedString>,
    /// AI actions lead with the Sparkle in `ai-2`.
    pub ai: bool,
}

impl SelectionToolbarAction {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        SelectionToolbarAction { id: id.into(), label: label.into(), ..Default::default() }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn ai(mut self, ai: bool) -> Self {
        self.ai = ai;
        self
    }
}

/// Where the toolbar sits relative to the selected text (web `anchor`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectionToolbarAnchor {
    #[default]
    Above,
    Below,
}

type ActionHandler = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct SelectionToolbar {
    id: ElementId,
    text: SharedString,
    actions: Vec<SelectionToolbarAction>,
    on_action: Option<ActionHandler>,
    open: bool,
    anchor: SelectionToolbarAnchor,
    style: StyleRefinement,
}

mod keys {
    use gpui::actions;
    actions!(horizon_chat_selection_toolbar, [Prev, Next, First, Last, Activate]);
}
use keys::{Activate, First, Last, Next, Prev};

const CONTEXT: &str = "HzSelectionToolbar";

struct Bound;
impl gpui::Global for Bound {}

/// Binds the toolbar's keys the first time one renders.
fn bind_keys(cx: &mut App) {
    if cx.has_global::<Bound>() {
        return;
    }
    cx.set_global(Bound);
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("left", Prev, context),
        KeyBinding::new("right", Next, context),
        KeyBinding::new("home", First, context),
        KeyBinding::new("end", Last, context),
        KeyBinding::new("enter", Activate, context),
        KeyBinding::new("space", Activate, context),
    ]);
}

/// Leading modifier glyphs are keys of their own; the rest ("Tab", "D", "F2") is one key (web `keysOf`).
fn keys_of(shortcut: &str) -> Vec<SharedString> {
    const MODIFIERS: [char; 4] = ['⌘', '⇧', '⌥', '⌃'];
    let chars: Vec<char> = shortcut.chars().collect();
    let mut n = 0;
    while n + 1 < chars.len() && MODIFIERS.contains(&chars[n]) {
        n += 1;
    }
    let mut keys: Vec<SharedString> = chars[..n].iter().map(|c| SharedString::from(c.to_string())).collect();
    keys.push(chars[n..].iter().collect::<String>().into());
    keys
}

impl SelectionToolbar {
    /// The action id `on_action` receives for the "Describe edits" prompt.
    pub const DESCRIBE: &'static str = "describe";

    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        SelectionToolbar {
            id: id.into(),
            text: text.into(),
            actions: Vec::new(),
            on_action: None,
            open: true,
            anchor: SelectionToolbarAnchor::Above,
            style: StyleRefinement::default(),
        }
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = SelectionToolbarAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// Called with the action id ([`SelectionToolbar::DESCRIBE`] for the prompt) and the selected text.
    pub fn on_action(mut self, handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    /// Shows the toolbar (the selected text always shows). Default true.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn anchor(mut self, anchor: SelectionToolbarAnchor) -> Self {
        self.anchor = anchor;
        self
    }
}

impl Styled for SelectionToolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Runs item `ix` (0 = Describe edits) and moves the roving stop to it.
fn run(ix: usize, ids: &[SharedString], text: &SharedString, current: &Entity<usize>, handler: &Option<ActionHandler>, window: &mut Window, cx: &mut App) {
    set_current(current, ix, cx);
    if let Some(handler) = handler {
        handler(&ids[ix], text, window, cx);
    }
}

fn set_current(current: &Entity<usize>, ix: usize, cx: &mut App) {
    current.update(cx, |value, cx| {
        if *value != ix {
            *value = ix;
            cx.notify();
        }
    });
}

impl RenderOnce for SelectionToolbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let SelectionToolbar { id, text, actions, on_action, open, anchor, style } = self;
        let sample = selected_text(&text, window, cx);
        let toolbar = open.then(|| {
            bind_keys(cx);
            let bar_id: ElementId = (id.clone(), "bar").into();
            let focus = interaction::focus(&bar_id, window, cx);
            let ids: Rc<[SharedString]> =
                std::iter::once(SharedString::new_static(Self::DESCRIBE)).chain(actions.iter().map(|a| a.id.clone())).collect();
            let last = ids.len() - 1;
            let current = window.use_keyed_state((id.clone(), "current"), cx, |_, _| 0usize);
            let at = (*current.read(cx)).min(last);
            let ring_on = |ix: usize| focus.visible && at == ix;

            let theme = cx.theme();
            let c = &theme.color;
            let (muted, subtle, fg, ai, ring) = (c.fg_muted, c.fg_subtle, c.fg, c.ai_2, c.focus_ring);
            let sm = theme.text.sm;
            let tray = theme.depth.tray.clone();

            let describe = {
                let (ids, text, current, handler) = (ids.clone(), text.clone(), current.clone(), on_action.clone());
                div()
                    .id((id.clone(), Self::DESCRIBE))
                    .role(Role::Button)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(sp(8.))
                    .h(sp(32.))
                    .pr(sp(8.))
                    .rounded_full()
                    .text_size(px(sm.size))
                    .line_height(px(sm.line_height))
                    .text_color(muted)
                    .whitespace_nowrap()
                    .hover(move |s| s.text_color(fg))
                    .on_click(move |_: &ClickEvent, window, cx| run(0, &ids, &text, &current, &handler, window, cx))
                    .child(Icon::new(IconName::PenLine).size(sp(14.)).color(subtle))
                    .child(web_text("Describe edits"))
                    .when(ring_on(0), |this| this.child(interaction::focus_ring(16., ring)))
            };
            let buttons = actions.iter().enumerate().map(|(i, action)| {
                let ix = i + 1;
                let (ids, text, current, handler) = (ids.clone(), text.clone(), current.clone(), on_action.clone());
                // 1.1 depth budget: the tray is raised, its actions are ghosts.
                let mut button = Button::new((id.clone(), action.id.clone()), action.label.clone())
                    .size(Size::Sm)
                    .variant(ButtonVariant::Ghost)
                    .tab_stop(false)
                    .on_click(move |_, window, cx| run(ix, &ids, &text, &current, &handler, window, cx));
                if action.ai {
                    button = button.leading_element(Icon::new(IconName::Sparkle).size(sp(14.)).color(ai));
                } else if let Some(icon) = action.icon {
                    button = button.leading(icon);
                }
                if let Some(shortcut) = &action.shortcut {
                    button = button.trailing_element(Kbd::new(keys_of(shortcut)));
                }
                if ring_on(ix) {
                    button = button.state(ControlState::Focused);
                }
                button
            });

            let step = |delta: isize| {
                let current = current.clone();
                move |cx: &mut App| {
                    let at = (*current.read(cx)).min(last) as isize;
                    set_current(&current, (at + delta).clamp(0, last as isize) as usize, cx);
                }
            };
            let (prev, next) = (step(-1), step(1));
            let (first, end) = (current.clone(), current.clone());
            let activate = {
                let (ids, text, current, handler) = (ids.clone(), text.clone(), current.clone(), on_action.clone());
                move |window: &mut Window, cx: &mut App| {
                    let at = (*current.read(cx)).min(last);
                    run(at, &ids, &text, &current, &handler, window, cx);
                }
            };
            let bar = div()
                .id(bar_id)
                .role(Role::Toolbar)
                .aria_label("Selection actions")
                .key_context(CONTEXT)
                .track_focus(&focus.handle)
                .on_action(move |_: &Prev, _, cx| prev(cx))
                .on_action(move |_: &Next, _, cx| next(cx))
                .on_action(move |_: &First, _, cx| set_current(&first, 0, cx))
                .on_action(move |_: &Last, _, cx| set_current(&end, last, cx))
                .on_action(move |_: &Activate, window, cx| activate(window, cx))
                .flex()
                .flex_none()
                .max_w_full()
                .items_center()
                .gap(sp(6.))
                .pl(sp(16.))
                .pr(sp(6.));
            Surface::on(bar, tray, 24.).height(48.).child(describe).children(buttons)
        });
        let mut root = div().flex().flex_col().items_center().gap(sp(8.)).max_w_full();
        root.style().refine(&style);
        match anchor {
            SelectionToolbarAnchor::Above => root.children(toolbar).child(sample),
            SelectionToolbarAnchor::Below => root.child(sample).children(toolbar),
        }
    }
}

/// The highlighted selection: `w-fit rounded-hz-chip bg-hz-selected px-1 font-hz-mono text-hz-base text-hz-fg`.
fn selected_text(text: &SharedString, window: &mut Window, cx: &mut App) -> gpui::Div {
    let theme = cx.theme();
    let (mono, base, radius, fill, fg) = (theme.font.mono.clone(), theme.text.base, theme.radius.chip, theme.color.selected, theme.color.fg);
    let line = exact_line_with(text.clone(), base.size, Some(mono.clone()), None, window);
    div()
        .flex()
        .flex_none()
        .px(sp(4.))
        .rounded(px(radius))
        .bg(fill)
        .font_family(mono)
        .text_size(px(base.size))
        .line_height(px(base.line_height))
        .text_color(fg)
        .child(line)
}
