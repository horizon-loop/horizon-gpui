//! Bench scenes (ported from the spike): fixed workloads that `measure` times in a plain window, outside the gallery
//! shell. A bench is one file here exposing `pub fn build(&mut Window, &mut App) -> AnyView`, registered in
//! [`BENCHES`].

use gpui::{AnyView, App, Pixels, Point, Size, Window, point, px};

mod board;
mod data;
mod data_long;
mod hello;
mod long;
mod stress;

pub struct Bench {
    pub name: &'static str,
    pub about: &'static str,
    /// Builds the bench's root view, once, inside its window.
    pub build: fn(&mut Window, &mut App) -> AnyView,
    /// Where `measure` sends its wheel events / pointer sweep, in window coordinates: over the scroll container.
    pub scroll_at: fn(Size<Pixels>) -> Point<Pixels>,
}

pub fn centre(size: Size<Pixels>) -> Point<Pixels> {
    point(size.width / 2., size.height / 2.)
}

/// Inside the Backlog column (90 cards), the board's longest: board columns scroll on their own.
fn board_backlog(size: Size<Pixels>) -> Point<Pixels> {
    point(px(board::FIRST_COLUMN_CENTRE_X), size.height / 2.)
}

pub const BENCHES: &[Bench] = &[
    Bench { name: "hello", about: "one Card with a Tag (smoke test)", build: hello::build, scroll_at: centre },
    Bench {
        name: "stress",
        about: "5,000 plain rows in one scroller, no virtualization (validates `measure`)",
        build: stress::build,
        scroll_at: centre,
    },
    Bench { name: "board", about: "Task board: 4 columns, 200 task cards", build: board::build, scroll_at: board_backlog },
    Bench { name: "long", about: "~6000 px page like the gallery's AI agents section", build: long::build, scroll_at: centre },
];

pub fn find(name: &str) -> Option<&'static Bench> {
    BENCHES.iter().find(|bench| bench.name == name)
}
