//! Gallery section for `horizon-actions` (cargo feature `actions`): every action component in its realistic states.
//! Owned by the actions slice; see `crate::registry`. One page of short rows (the page is a virtualized list).
//!
//! Idle at 0 frames: the live dots pulse forever, so they show only behind the "Play animations" toggle; the
//! segmented indicator's glide runs only while it moves (an isolated view).

use crate::registry::{Page, Section};
use gpui::{App, AppContext, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
use horizon_actions::prelude::*;
use horizon_core::Size;
use horizon_core::prelude::*;

pub const SECTIONS: &[Section] = &[Section { id: "actions", title: "Actions", build: actions }];

/// A wrapping row of demos.
fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(12.))
}

fn key(id: &'static str, label: &'static str, icon: IconName) -> Key {
    Key::new(id, icon).label(label)
}

fn actions(page: &mut Page, _window: &mut Window, cx: &mut App) {
    // Groups first: `measure actions --click` opens the SplitButton menu without scrolling.
    groups(page);
    keys(page, cx);
    toolbars(page);
    choices(page, cx);
    links(page);
}

/// The live keys pulse while playing; paused they show their resting look without the dot.
struct LiveKeys {
    playing: bool,
}

impl Render for LiveKeys {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        let toggle = Button::new("live-toggle", if playing { "Pause" } else { "Play animations" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.playing = !this.playing;
                cx.notify();
            }));
        let live = |key: Key, live: KeyLive| if playing { key.live(live) } else { key };
        row().child(toggle).child(
            Toolbar::new("live")
                .aria_label("Run controls")
                .gap(px(6.))
                .child(live(key("ask", "Ask Apollo", IconName::Sparkles).tone(KeyTone::Ai).default_pressed(true), KeyLive::Ai))
                .child(key("run", "Run", IconName::Play))
                .child(live(key("note", "Note", IconName::StickyNote).default_pressed(true), KeyLive::Live))
                .child(key("stop", "Stop", IconName::Stop).tone(KeyTone::Danger))
                .child(key("zoom-out", "Zoom out", IconName::ZoomOut))
                .child(key("fit", "Fit", IconName::Scan))
                .child(key("zoom-in", "Zoom in", IconName::ZoomIn)),
        )
    }
}

fn keys(page: &mut Page, cx: &mut App) {
    page.heading("Key", Some("In a toolbar, keys are ghosts: hover and press tint, a toggle that is on is the one raised key. Standalone keys are keycaps that sink 1px. Arrow keys move between keys."));
    page.demo("Static states; tones and toggles (click to toggle)", |_, _| {
        row()
            .child(
                Toolbar::new("states")
                    .aria_label("Key states")
                    .child(key("zoom-in", "Zoom in", IconName::ZoomIn).state(ControlState::Hover))
                    .child(key("zoom-out", "Zoom out", IconName::ZoomOut).state(ControlState::Pressed))
                    .child(key("fit", "Fit", IconName::Scan).state(ControlState::Focused))
                    .child(key("grid", "Grid", IconName::Grid).disabled(true)),
            )
            .child(
                Toolbar::new("tones")
                    .aria_label("Run controls")
                    .gap(px(6.))
                    .child(key("ask", "Ask Apollo", IconName::Sparkles).tone(KeyTone::Ai).default_pressed(false))
                    .child(key("run", "Run", IconName::Play))
                    .child(key("debug", "Debug", IconName::Debug))
                    .child(key("stop", "Stop", IconName::Stop).tone(KeyTone::Danger))
                    .child(ToolbarSeparator::new())
                    .child(key("note", "Note", IconName::StickyNote).default_pressed(true))
                    .child(key("draw", "Draw", IconName::PenLine).default_pressed(false)),
            )
    });
    let live = cx.new(|_| LiveKeys { playing: false });
    page.demo("Live dots (isolated animated views; nothing draws while paused)", move |_, _| live.clone());
    page.demo("Sizes and shapes", |_, _| {
        row()
            .child(
                Toolbar::new("md")
                    .aria_label("Medium keys")
                    .child(key("text", "Text", IconName::Type))
                    .child(key("text-round", "Text round", IconName::Type).shape(KeyShape::Round))
                    .child(key("undo", "Undo", IconName::Undo))
                    .child(key("redo", "Redo", IconName::Redo).shape(KeyShape::Round)),
            )
            .child(
                Toolbar::new("sm")
                    .size(KeySize::Sm)
                    .aria_label("Small keys")
                    .child(key("text", "Text", IconName::Type))
                    .child(key("text-round", "Text round", IconName::Type).shape(KeyShape::Round))
                    .child(key("cut", "Cut", IconName::Cut))
                    .child(key("copy", "Copy", IconName::Copy))
                    .child(key("paste", "Paste", IconName::Clipboard))
                    .child(ToolbarSeparator::new())
                    .child(key("delete", "Delete", IconName::Trash).tone(KeyTone::Danger)),
            )
    });
}

fn toolbars(page: &mut Page) {
    page.heading("Toolbar", Some("A raised tray of keys; one tab stop, arrows, Home and End move inside it."));
    page.demo("Canvas tools", |_, _| {
        Toolbar::new("canvas")
            .aria_label("Canvas tools")
            .child(key("select", "Select", IconName::Pointer))
            .child(key("text", "Text", IconName::Type))
            .child(key("note", "Note", IconName::StickyNote).default_pressed(true))
            .child(key("image", "Image", IconName::Image))
            .child(key("link", "Link", IconName::Link))
            .child(key("draw", "Draw", IconName::PenLine))
            .child(ToolbarSeparator::new())
            .child(key("grid", "Grid", IconName::Grid))
            .child(key("layout", "Layout", IconName::Layout))
            .child(ToolbarSeparator::new())
            .child(ToolbarSearch::new("search").shortcut(["⌘", "K"]))
            .child(ToolbarSeparator::new())
            .child(key("zoom-out", "Zoom out", IconName::ZoomOut))
            .child(key("fit", "Fit", IconName::Scan))
            .child(key("zoom-in", "Zoom in", IconName::ZoomIn))
    });
    page.demo("Compact", |_, _| {
        Toolbar::new("compact")
            .size(KeySize::Sm)
            .aria_label("Compact")
            .child(key("select", "Select", IconName::Pointer))
            .child(key("text", "Text", IconName::Type).shape(KeyShape::Round))
            .child(ToolbarSeparator::new())
            .child(key("undo", "Undo", IconName::Undo))
            .child(key("redo", "Redo", IconName::Redo))
            .child(key("grid", "Grid", IconName::Grid).disabled(true))
            .child(ToolbarSeparator::new())
            .child(ToolbarSearch::new("search").width(160.).shortcut(["⌘", "K"]))
    });
    page.demo("ToolbarSearch", |_, _| {
        row()
            .child(ToolbarSearch::new("files").width(280.).placeholder("Search files and symbols").shortcut(["⌘", "P"]))
            .child(ToolbarSearch::new("focused").width(200.).placeholder("Focused").state(ControlState::Focused))
            .child(ToolbarSearch::new("indexing").width(200.).placeholder("Indexing…").shortcut(["⌘", "K"]).disabled(true))
    });
}

/// Controlled demos: the page owns the values, the controls report changes.
struct Choices {
    view: SharedString,
    range: SharedString,
    wrap: bool,
}

impl Render for Choices {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = SegmentedControl::new(
            "view",
            [
                SegmentedOption::new("code", "Code").icon(IconName::FileCode),
                SegmentedOption::new("split", "Split").icon(IconName::PanelRight),
                SegmentedOption::new("preview", "Preview").icon(IconName::Image),
            ],
        )
        .value(self.view.clone())
        .aria_label("Editor mode")
        .on_value_change(cx.listener(|this, value: &SharedString, _, cx| {
            this.view = value.clone();
            cx.notify();
        }));
        let range = SegmentedControl::new(
            "range",
            [
                SegmentedOption::new("24h", "24h"),
                SegmentedOption::new("7d", "7d"),
                SegmentedOption::new("30d", "30d"),
                SegmentedOption::new("90d", "90d").disabled(true),
            ],
        )
        .value(self.range.clone())
        .size(Size::Sm)
        .aria_label("Range")
        .on_value_change(cx.listener(|this, value: &SharedString, _, cx| {
            this.range = value.clone();
            cx.notify();
        }));
        let wrap = ToggleButton::new("wrap", if self.wrap { "Wrap: on" } else { "Wrap: off" })
            .pressed(self.wrap)
            .on_pressed_change(cx.listener(|this, value: &bool, _, cx| {
                this.wrap = *value;
                cx.notify();
            }));
        row().child(view).child(range).child(wrap)
    }
}

fn choices(page: &mut Page, cx: &mut App) {
    page.heading("SegmentedControl and ToggleButton", Some("Exclusive choice with a sliding keycap; buttons that stay on."));
    let choices = cx.new(|_| Choices { view: "code".into(), range: "7d".into(), wrap: true });
    page.demo("Controlled (the page owns the values)", move |_, _| choices.clone());
    page.demo("Segmented sizes", |_, _| {
        let options = || {
            [SegmentedOption::new("code", "Code"), SegmentedOption::new("split", "Split"), SegmentedOption::new("preview", "Preview")]
        };
        row().children([(Size::Sm, "code"), (Size::Md, "split"), (Size::Lg, "preview")].map(|(size, value)| {
            SegmentedControl::new(SharedString::from(format!("size-{size:?}")), options()).size(size).default_value(value)
        }))
    });
    page.demo("Segmented static states", |_, _| {
        let options = || [SegmentedOption::new("code", "Code"), SegmentedOption::new("split", "Split")];
        row()
            .child(SegmentedControl::new("st-hover", options()).state(ControlState::Hover))
            .child(SegmentedControl::new("st-pressed", options()).state(ControlState::Pressed))
            .child(SegmentedControl::new("st-focused", options()).state(ControlState::Focused))
            .child(SegmentedControl::new("st-disabled", options()).disabled(true))
    });
    page.demo("ToggleButton", |_, _| {
        row()
            .child(ToggleButton::new("case", "Match case").default_pressed(true))
            .child(ToggleButton::new("whitespace", "Show whitespace").leading(IconName::Eye))
            .child(ToggleButton::new("regex-sm", "Regex").size(Size::Sm).default_pressed(true))
            .child(ToggleButton::new("hover", "Hover").state(ControlState::Hover))
            .child(ToggleButton::new("disabled-on", "Disabled on").disabled(true).default_pressed(true))
    });
}

fn links(page: &mut Page) {
    page.heading("Link", Some("Inline text links; underline on hover; Enter activates."));
    page.demo("Variants", |_, _| {
        row()
            .gap(px(20.))
            .child(Link::new("docs", "Open documentation").on_click(|_, _, _| {}))
            .child(Link::new("notes", "Release notes").href("https://example.com").external(true))
            .child(Link::new("skip", "Skip for now").muted(true).on_click(|_, _, _| {}))
            .child(Link::new("hover", "Hovered").state(ControlState::Hover))
            .child(Link::new("changelog", "Changelog").on_click(|_, _, _| {}))
            .child(Link::new("status", "Status page").href("https://example.com").external(true).muted(true))
    });
}

fn groups(page: &mut Page) {
    page.heading("ButtonGroup and SplitButton", Some("Grouped buttons; a main action with a menu of related ones."));
    page.demo("ButtonGroup", |_, _| {
        row()
            .gap(px(16.))
            .child(
                ButtonGroup::new("range")
                    .attached(true)
                    .child(Button::new("day", "Day"))
                    .child(Button::new("week", "Week"))
                    .child(Button::new("month", "Month")),
            )
            .child(
                ButtonGroup::new("history")
                    .attached(true)
                    .size(Size::Sm)
                    .child(Button::new("undo", "Undo").leading(IconName::Undo))
                    .child(Button::new("redo", "Redo").leading(IconName::Redo)),
            )
            .child(
                ButtonGroup::new("footer")
                    .child(Button::new("cancel", "Cancel").variant(ButtonVariant::Ghost))
                    .child(Button::new("save", "Save").variant(ButtonVariant::Primary)),
            )
    });
    page.demo("SplitButton (the chevron opens the menu)", |_, _| {
        row()
            .child(SplitButton::new("disabled", "Run tests").disabled(true).menu(run_menu()))
            .child(SplitButton::new("run", "Run tests").menu(run_menu()))
            .child(SplitButton::new("deploy", "Deploy").variant(SplitVariant::Secondary).menu([
                SplitMenuItem::new("Deploy to staging").shortcut("⌘D"),
                SplitMenuItem::new("Deploy to production"),
                SplitMenuItem::new("Roll back last release"),
            ]))
            .child(SplitButton::new("small", "Run tests").size(Size::Sm).menu(run_menu()))
    });
}

fn run_menu() -> [SplitMenuItem; 4] {
    [
        SplitMenuItem::new("Run tests").shortcut("⌘R"),
        SplitMenuItem::new("Run in watch mode"),
        SplitMenuItem::new("Debug").shortcut("⌘⇧D"),
        SplitMenuItem::new("Profile build"),
    ]
}
