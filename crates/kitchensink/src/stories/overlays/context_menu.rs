//! Web preview stories `ContextMenu/*` (`horizon-ui/.design-sync/previews/ContextMenu.tsx`). The web
//! story right-clicks its target 40px right and 30px down from the target's corner once it laid out; the stories open
//! the menu at the same point after the first frame. Shoot as `ContextMenu/FileActions@400,
//! ContextMenu/EditorWithModelRadio@400,ContextMenu/DarkTheme@400`.

use super::{settled, stage};
use crate::registry::{ElementFn, Story, element_fn};
use gpui::{App, ParentElement, Window, point, px};
use horizon_core::prelude::*;
use horizon_overlays::{context_menu_target, prelude::*};
use std::cell::Cell;
use std::rc::Rc;

/// Web `EDITOR_ITEMS`.
fn editor_items() -> Vec<MenuItem> {
    vec![
        MenuItem::action("cut", "Cut").icon(IconName::Cut).shortcut("⌘X"),
        MenuItem::action("copy", "Copy").icon(IconName::Copy).shortcut("⌘C"),
        MenuItem::action("paste", "Paste").icon(IconName::Clipboard).shortcut("⌘V").disabled(true),
        MenuItem::separator("s1"),
        MenuItem::label("model", "Model"),
        MenuItem::radio(
            "tier",
            "apollo-balanced",
            [("apollo-fast", "Apollo Fast"), ("apollo-balanced", "Apollo Balanced"), ("apollo-deep", "Apollo Deep")],
        ),
        MenuItem::separator("s2"),
        MenuItem::action("delete", "Delete").icon(IconName::Trash).danger(true),
    ]
}

/// A context menu on `label`'s dashed target, opened at the web story's right-click point (stage padding 24 + 40,
/// 24 + 30) after the first frame.
fn story(label: Option<&'static str>, items: fn() -> Vec<MenuItem>, _: &mut Window, cx: &mut App) -> ElementFn {
    settled(cx);
    let opened = Rc::new(Cell::new(false));
    element_fn(move |window, cx| {
        if !opened.replace(true) {
            window.defer(cx, move |window, cx| {
                ContextMenu::open_at(point(px(64.), px(54.)), items(), window, cx);
            });
        }
        let menu = ContextMenu::new("context", items());
        let menu = match label {
            Some(label) => menu.child(context_menu_target("target", label, cx)),
            None => menu,
        };
        stage(520., cx).child(menu)
    })
}

pub const FILE_ACTIONS: Story = Story {
    component: "ContextMenu",
    story: "FileActions",
    width: 400.,
    height: 520.,
    build: |window, cx| story(None, default_menu_items, window, cx),
};

pub const EDITOR_WITH_MODEL_RADIO: Story = Story {
    component: "ContextMenu",
    story: "EditorWithModelRadio",
    width: 400.,
    height: 520.,
    build: |window, cx| story(Some("Right-click the selection"), editor_items, window, cx),
};

pub const DARK_THEME: Story = Story {
    component: "ContextMenu",
    story: "DarkTheme",
    width: 400.,
    height: 520.,
    build: |window, cx| story(Some("Right-click the selection"), editor_items, window, cx),
};
