//! Story registry: every category's fidelity stories, compiled in behind its cargo feature. A category fills
//! `stories/<cat>/mod.rs` (`pub const STORIES: &[Story]`); this file only lists them.

use crate::registry::Story;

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
#[cfg(feature = "openui")]
mod openui;

const GROUPS: &[&[Story]] = &[
    #[cfg(feature = "basics")]
    basics::STORIES,
    #[cfg(feature = "infra")]
    infra::STORIES,
    #[cfg(feature = "actions")]
    actions::STORIES,
    #[cfg(feature = "choice")]
    choice::STORIES,
    #[cfg(feature = "fields")]
    fields::STORIES,
    #[cfg(feature = "data")]
    data::STORIES,
    #[cfg(feature = "tables")]
    tables::STORIES,
    #[cfg(feature = "feedback")]
    feedback::STORIES,
    #[cfg(feature = "overlays")]
    overlays::STORIES,
    #[cfg(feature = "navigation")]
    navigation::STORIES,
    #[cfg(feature = "text")]
    text::STORIES,
    #[cfg(feature = "chat")]
    chat::STORIES,
    #[cfg(feature = "agents")]
    agents::STORIES,
    #[cfg(feature = "shell")]
    shell::STORIES,
    #[cfg(feature = "editor")]
    editor::STORIES,
    #[cfg(feature = "a2ui")]
    a2ui::STORIES,
    #[cfg(feature = "openui")]
    openui::STORIES,
];

pub fn all() -> impl Iterator<Item = &'static Story> {
    GROUPS.iter().flat_map(|group| group.iter())
}

/// `<Component>/<Story>`.
pub fn find(name: &str) -> Option<&'static Story> {
    all().find(|story| story.matches(name))
}

#[cfg(test)]
mod tests {
    #[test]
    fn story_names_are_unique() {
        let mut names: Vec<_> = super::all().map(|story| (story.component, story.story)).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "duplicate story");
    }
}
