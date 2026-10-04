//! Web preview stories `DropdownMenu/*` (`horizon-ui/.design-sync/previews/DropdownMenu.tsx`). The
//! menu overflows the web story box: shoot as `DropdownMenu/Default@320,DropdownMenu/SubmenuOpen@560,
//! DropdownMenu/CustomTriggerRadio@320,DropdownMenu/DarkTheme@560`.

use super::{settled, stage};
use crate::registry::{Story, element_fn};
use gpui::ParentElement;
use horizon_core::prelude::*;
use horizon_overlays::prelude::*;

/// Web `FILE_ITEMS`: the default menu with a disabled row, a default-open submenu and two checkboxes.
fn file_items() -> Vec<MenuItem> {
    vec![
        MenuItem::action("copy-path", "Copy path").icon(IconName::Copy).shortcut("⌘⇧C"),
        MenuItem::action("copy-link", "Copy link").icon(IconName::Link),
        MenuItem::action("open-window", "Open in new window").icon(IconName::ExternalLink).disabled(true),
        MenuItem::submenu(
            "edit",
            "Edit",
            vec![
                MenuItem::action("rename", "Rename").shortcut("F2"),
                MenuItem::action("duplicate", "Duplicate").shortcut("⌘D"),
                MenuItem::action("move", "Move to…"),
            ],
        )
        .icon(IconName::Edit)
        .default_open(true),
        MenuItem::separator("s1"),
        MenuItem::checkbox("wrap", "Wrap lines", true),
        MenuItem::checkbox("minimap", "Minimap", false),
        MenuItem::separator("s2"),
        MenuItem::action("delete", "Delete").icon(IconName::Trash).danger(true),
    ]
}

/// Web `SORT_ITEMS`.
fn sort_items() -> Vec<MenuItem> {
    vec![
        MenuItem::label("sort", "Sort invoices by"),
        MenuItem::radio("order", "due", [("due", "Due date"), ("amount", "Amount"), ("customer", "Customer")]),
        MenuItem::separator("s1"),
        MenuItem::checkbox("paid", "Show paid invoices", false),
    ]
}

pub const DEFAULT: Story = Story {
    component: "DropdownMenu",
    story: "Default",
    width: 320.,
    height: 520.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| stage(520., cx).child(DropdownMenu::new("menu", default_menu_items()).default_open(true)))
    },
};

pub const SUBMENU_OPEN: Story = Story {
    component: "DropdownMenu",
    story: "SubmenuOpen",
    width: 560.,
    height: 520.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| stage(520., cx).child(DropdownMenu::new("menu", file_items()).default_open(true)))
    },
};

pub const CUSTOM_TRIGGER_RADIO: Story = Story {
    component: "DropdownMenu",
    story: "CustomTriggerRadio",
    width: 320.,
    height: 520.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| {
            stage(520., cx).child(DropdownMenu::new("sort-menu", sort_items()).default_open(true).trigger_with(|menu| {
                Button::new("sort-trigger", "Due date")
                    .variant(ButtonVariant::Secondary)
                    .leading(IconName::SortDesc)
                    .trailing(IconName::ChevronDown)
                    .on_click(move |event, window, cx| menu.toggle(event.is_keyboard(), window, cx))
            }))
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "DropdownMenu",
    story: "DarkTheme",
    width: 560.,
    height: 520.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| stage(520., cx).child(DropdownMenu::new("menu", file_items()).default_open(true)))
    },
};
