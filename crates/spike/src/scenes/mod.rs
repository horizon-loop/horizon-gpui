//! Scene registry. A scene is one file in this directory exposing `pub fn build(&mut Window, &mut App) -> AnyView`,
//! registered in [`SCENES`].

use gpui::{AnyView, App, Pixels, Point, Size, Window, point, px};

mod board;
mod data;
mod data_long;
mod fid_card;
mod fid_tag;
mod hello;
mod long;
mod stress;

pub struct Scene {
    pub name: &'static str,
    pub about: &'static str,
    /// Builds the scene's root view, once, inside its window.
    pub build: fn(&mut Window, &mut App) -> AnyView,
    /// Where `measure` sends its wheel events, in window coordinates: a point over the scene's scroll container.
    pub scroll_at: fn(Size<Pixels>) -> Point<Pixels>,
}

fn centre(size: Size<Pixels>) -> Point<Pixels> {
    point(size.width / 2., size.height / 2.)
}

/// Inside the Backlog column (90 cards), the board's longest: board columns scroll on their own.
fn board_backlog(size: Size<Pixels>) -> Point<Pixels> {
    point(px(board::FIRST_COLUMN_CENTRE_X), size.height / 2.)
}

pub const SCENES: &[Scene] = &[
    Scene { name: "hello", about: "one Card with a Tag (smoke test)", build: hello::build, scroll_at: centre },
    Scene {
        name: "stress",
        about: "5,000 plain rows in one scroller, no virtualization (validates `measure`)",
        build: stress::build,
        scroll_at: centre,
    },
    Scene {
        name: "board",
        about: "Task board: 4 columns, 200 task cards",
        build: board::build,
        scroll_at: board_backlog,
    },
    Scene { name: "long", about: "~6000 px page like the gallery's AI agents section", build: long::build, scroll_at: centre },
    Scene { name: "fid-card", about: "web story Card/Elevations, for pixel comparison", build: fid_card::build, scroll_at: centre },
    Scene { name: "fid-tag", about: "web story Tag/Plain, for pixel comparison", build: fid_tag::build, scroll_at: centre },
    Scene {
        name: "fid-tag-cat",
        about: "web story Tag/Categories, for pixel comparison",
        build: fid_tag::build_categories,
        scroll_at: centre,
    },
    Scene {
        name: "fid-card-int",
        about: "web story Card/Interactive (rest, static hover, disabled), for pixel comparison",
        build: fid_card::build_interactive,
        scroll_at: centre,
    },
    Scene {
        name: "fid-tag-rm",
        about: "web story Tag/Removable, for pixel comparison",
        build: fid_tag::build_removable,
        scroll_at: centre,
    },
];

pub fn find(name: &str) -> Option<&'static Scene> {
    SCENES.iter().find(|scene| scene.name == name)
}
