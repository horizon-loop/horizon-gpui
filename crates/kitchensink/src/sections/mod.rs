//! Section registry: the sidebar groups, in order. The app's own `Foundations` group comes first (tokens, owned by
//! the app), then one group per category, compiled in behind its cargo feature. A category fills
//! `sections/<cat>/mod.rs` (`pub const SECTIONS: &[Section]`); this file only lists them.

use crate::registry::{Category, Section};

mod foundations;
#[cfg(feature = "basics")]
mod basics;
#[cfg(feature = "infra")]
mod infra;
#[cfg(feature = "actions")]
mod actions;
#[cfg(feature = "choice")]
mod choice;
#[cfg(feature = "fields")]
mod fields;
#[cfg(feature = "data")]
mod data;
#[cfg(feature = "tables")]
mod tables;
#[cfg(feature = "feedback")]
mod feedback;
#[cfg(feature = "overlays")]
mod overlays;
#[cfg(feature = "navigation")]
mod navigation;
#[cfg(feature = "text")]
mod text;
#[cfg(feature = "chat")]
mod chat;
#[cfg(feature = "agents")]
mod agents;
#[cfg(feature = "shell")]
mod shell;
#[cfg(feature = "editor")]
mod editor;
#[cfg(feature = "a2ui")]
mod a2ui;

pub const CATEGORIES: &[Category] = &[
    Category { title: "Foundations", sections: foundations::SECTIONS },
    #[cfg(feature = "basics")]
    Category { title: "Basics", sections: basics::SECTIONS },
    #[cfg(feature = "infra")]
    Category { title: "Infra", sections: infra::SECTIONS },
    #[cfg(feature = "actions")]
    Category { title: "Actions", sections: actions::SECTIONS },
    #[cfg(feature = "choice")]
    Category { title: "Choice", sections: choice::SECTIONS },
    #[cfg(feature = "fields")]
    Category { title: "Fields", sections: fields::SECTIONS },
    #[cfg(feature = "data")]
    Category { title: "Data", sections: data::SECTIONS },
    #[cfg(feature = "tables")]
    Category { title: "Tables", sections: tables::SECTIONS },
    #[cfg(feature = "feedback")]
    Category { title: "Feedback", sections: feedback::SECTIONS },
    #[cfg(feature = "overlays")]
    Category { title: "Overlays", sections: overlays::SECTIONS },
    #[cfg(feature = "navigation")]
    Category { title: "Navigation", sections: navigation::SECTIONS },
    #[cfg(feature = "text")]
    Category { title: "Text", sections: text::SECTIONS },
    #[cfg(feature = "chat")]
    Category { title: "Chat", sections: chat::SECTIONS },
    #[cfg(feature = "agents")]
    Category { title: "Agents", sections: agents::SECTIONS },
    #[cfg(feature = "shell")]
    Category { title: "Shell", sections: shell::SECTIONS },
    #[cfg(feature = "editor")]
    Category { title: "Editor", sections: editor::SECTIONS },
    #[cfg(feature = "a2ui")]
    Category { title: "A2UI", sections: a2ui::SECTIONS },
];

/// Every section, in sidebar order.
pub fn all() -> impl Iterator<Item = &'static Section> {
    CATEGORIES.iter().flat_map(|category| category.sections)
}

pub fn find(id: &str) -> Option<&'static Section> {
    all().find(|section| section.id == id)
}

/// The sidebar group a section belongs to.
pub fn category_of(id: &str) -> Option<&'static Category> {
    CATEGORIES.iter().find(|category| category.sections.iter().any(|section| section.id == id))
}

#[cfg(test)]
mod tests {
    #[test]
    fn section_ids_are_unique() {
        let mut ids: Vec<_> = super::all().map(|section| section.id).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "duplicate section id");
    }
}
