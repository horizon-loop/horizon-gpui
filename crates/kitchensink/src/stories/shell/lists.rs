//! Web preview stories `EditorTabs/*`, `ProblemsList/*`, `SettingsLayout/*`
//! (`horizon-ui/.design-sync/previews/`).

use super::fixtures::{ModelsForm, caption, demo_problems, demo_tabs, editor_general_page, flat_problems, shell_card};
use crate::registry::{Story, element_fn};
use gpui::{App, AppContext, Entity, IntoElement, ParentElement, Styled, Window, div, px};
use horizon_core::prelude::*;
use horizon_shell::prelude::*;
use horizon_shell::default_settings_tree;
use std::rc::Rc;

// ---- EditorTabs ----------------------------------------------------------------------------------------------------

fn demo_strip(cx: &mut App) -> Entity<EditorTabs> {
    cx.new(|cx| EditorTabs::new("tabs", demo_tabs(), cx))
}

pub const TABS_DIRTY_PREVIEW_PINNED: Story = Story {
    component: "EditorTabs",
    story: "DirtyPreviewPinned",
    width: 640.,
    height: 94.,
    build: |_, cx| {
        let tabs = demo_strip(cx);
        element_fn(move |_, cx| {
            div()
                .p(px(16.))
                .child(caption("Dirty, plain, preview (italic) and pinned tabs", cx).mb(px(8.)))
                .child(shell_card(cx).child(tabs.clone()))
        })
    },
};

pub const TABS_WITH_ACTIONS: Story = Story {
    component: "EditorTabs",
    story: "WithActions",
    width: 640.,
    height: 72.,
    build: |_, cx| {
        let tabs = cx.new(|cx| {
            EditorTabs::new(
                "tabs",
                [
                    EditorTab::new("invoice", "InvoiceService.kt").kind(FileKind::Kotlin).dirty(true),
                    EditorTab::new("rates", "RateTable.kt").kind(FileKind::Kotlin),
                    EditorTab::new("test", "InvoiceServiceTest.kt").kind(FileKind::Kotlin),
                    EditorTab::new("cfg", "service.yaml"),
                ],
                cx,
            )
            .default_active("rates")
            .actions(|_, _| {
                vec![
                    IconButton::new("split", IconName::PanelRight).label("Split right").size(Size::Sm),
                    IconButton::new("more", IconName::MoreHorizontal).label("Tab actions").size(Size::Sm),
                ]
            })
        });
        element_fn(move |_, cx| div().p(px(16.)).child(shell_card(cx).child(tabs.clone())))
    },
};

pub const TABS_DARK_THEME: Story = Story {
    component: "EditorTabs",
    story: "DarkTheme",
    width: 640.,
    height: 88.,
    build: |_, cx| {
        let tabs = demo_strip(cx);
        element_fn(move |_, cx| {
            div().p(px(16.)).pb(px(32.)).bg(cx.theme().color.canvas).child(shell_card(cx).child(tabs.clone()))
        })
    },
};

// ---- ProblemsList --------------------------------------------------------------------------------------------------

fn problems_panel(list: &Entity<ProblemsList>, height: f32, cx: &App) -> impl IntoElement {
    shell_card(cx).h(px(height)).child(div().flex().flex_col().flex_1().min_h_0().child(list.clone()))
}

pub const PROBLEMS_GROUPED_BY_FILE: Story = Story {
    component: "ProblemsList",
    story: "GroupedByFile",
    width: 560.,
    height: 380.,
    build: |_, cx| {
        let list = cx.new(|cx| ProblemsList::new("problems", demo_problems(), cx).corner_radii(20., 20.));
        element_fn(move |_, cx| div().p(px(16.)).pb(px(24.)).child(problems_panel(&list, 340., cx)))
    },
};

pub const PROBLEMS_FLAT_EVERY_SEVERITY: Story = Story {
    component: "ProblemsList",
    story: "FlatEverySeverity",
    width: 560.,
    height: 200.,
    build: |_, cx| {
        let list = cx.new(|cx| ProblemsList::new("problems", flat_problems(), cx).group_by_file(false).corner_radii(20., 20.));
        element_fn(move |_, cx| div().p(px(16.)).pb(px(24.)).child(problems_panel(&list, 160., cx)))
    },
};

pub const PROBLEMS_DARK_THEME: Story = Story {
    component: "ProblemsList",
    story: "DarkTheme",
    width: 560.,
    height: 388.,
    build: |_, cx| {
        let list = cx.new(|cx| ProblemsList::new("problems", demo_problems(), cx).corner_radii(20., 20.));
        element_fn(move |_, cx| {
            div().p(px(16.)).pb(px(32.)).bg(cx.theme().color.canvas).child(problems_panel(&list, 340., cx))
        })
    },
};

// ---- SettingsLayout ------------------------------------------------------------------------------------------------

/// The web demo: default tree, Apollo › Models selected, the Models form on that page.
pub fn models_settings(
    id: &'static str,
    search: Option<&'static str>,
    modified: bool,
    window: &mut Window,
    cx: &mut App,
) -> Entity<SettingsLayout> {
    let form = Rc::new(ModelsForm::new(window, cx));
    cx.new(|cx| {
        let layout = SettingsLayout::new(id, default_settings_tree(), cx)
            .default_selected("apollo-models", cx)
            .modified(modified)
            .content(move |page, _, cx| (page.as_ref() == "apollo-models").then(|| form.render(cx)));
        match search {
            Some(query) => layout.default_search(query, cx),
            None => layout,
        }
    })
}

fn frame(layout: &Entity<SettingsLayout>) -> gpui::Div {
    div().flex().h(px(640.)).child(div().flex().flex_1().child(layout.clone()))
}

pub const SETTINGS_APOLLO_MODELS: Story = Story {
    component: "SettingsLayout",
    story: "ApolloModels",
    width: 900.,
    height: 640.,
    build: |window, cx| {
        let layout = models_settings("settings", None, false, window, cx);
        element_fn(move |_, _| frame(&layout))
    },
};

pub const SETTINGS_SEARCH_MODIFIED: Story = Story {
    component: "SettingsLayout",
    story: "SearchModified",
    width: 900.,
    height: 640.,
    build: |window, cx| {
        let layout = models_settings("settings", Some("mo"), true, window, cx);
        element_fn(move |_, _| frame(&layout))
    },
};

pub const SETTINGS_EDITOR_GENERAL: Story = Story {
    component: "SettingsLayout",
    story: "EditorGeneral",
    width: 900.,
    height: 640.,
    build: |_, cx| {
        let layout = cx.new(|cx| {
            SettingsLayout::new("settings", default_settings_tree(), cx)
                .default_selected("editor-general", cx)
                .modified(true)
                .content(|_, _, _| Some(editor_general_page()))
        });
        element_fn(move |_, _| frame(&layout))
    },
};

pub const SETTINGS_DARK_THEME: Story = Story {
    component: "SettingsLayout",
    story: "DarkTheme",
    width: 900.,
    height: 640.,
    build: |window, cx| {
        let layout = models_settings("settings", None, true, window, cx);
        element_fn(move |_, cx| frame(&layout).bg(cx.theme().color.canvas))
    },
};
