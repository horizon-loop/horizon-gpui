//! The smallest HorizonUI app: one window with a card holding a text field, a theme switch, a badge and two buttons.
//! `cargo run -p hello`.

use horizon::gpui::{
    App, Bounds, Entity, QuitMode, SharedString, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, size,
};
use horizon::prelude::*;

fn main() {
    horizon::gpui_platform::application()
        // 1. HorizonUI's icons, served from the binary.
        .with_assets(horizon::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            // 2. Fonts, theme and component setup, once before the first window.
            horizon::init(ThemeOptions::new(ThemeName::Light), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(520.), px(400.)), cx))),
                titlebar: Some(TitlebarOptions { title: Some("Hello".into()), ..Default::default() }),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                let hello = cx.new(|cx| Hello::new(window, cx));
                // 3. Each window's root: theme fill, base text style, overlays and focus handling.
                horizon::infra::window_root(hello.into(), window, cx)
            })
            .expect("open window");
            cx.activate(true);
        });
}

struct Hello {
    name: Entity<TextField>,
}

impl Hello {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| TextField::new("name", window, cx).placeholder("my-app"));
        Hello { name }
    }
}

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = SegmentedControl::new(
            "theme",
            [
                SegmentedOption::new("light", "Light").icon(IconName::Sun),
                SegmentedOption::new("dark", "Dark").icon(IconName::Moon),
            ],
        )
        .value(cx.theme().name.as_str())
        .aria_label("Theme")
        .on_value_change(|value: &SharedString, _, cx| {
            if let Some(name) = ThemeName::parse(value) {
                Theme::set(name, cx);
            }
        });

        let name = self.name.clone();
        let buttons = inline(2)
            .w_full()
            .justify_end()
            .child(Button::new("cancel", "Cancel").on_click(|_, _, cx| cx.quit()))
            .child(
                Button::new("create", "Create")
                    .variant(ButtonVariant::Primary)
                    .on_click(move |_, _, cx| println!("Creating {}", name.read(cx).value())),
            );

        let card = Card::new("project")
            .w(px(400.))
            .title("New project")
            .description("HorizonUI in plain Rust on GPUI.")
            .actions(Badge::new("Rust"))
            .child(FormField::new().label("Name").child(self.name.clone()))
            .child(div().flex().child(theme))
            .footer(buttons);

        div().size_full().flex().items_center().justify_center().child(card)
    }
}
