//! `spike`: HorizonUI-on-GPUI scenes plus the check-loop tooling (`run`, `measure`, `shot`). See README.md.

mod measure;
mod scenes;
#[cfg(feature = "shot")]
mod shot;

use gpui::{
    AnyView, App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, Styled, TitlebarOptions, Window,
    WindowBounds, WindowHandle, WindowOptions, div, px, size,
};
use horizon::{ActiveTheme, Theme, ThemeName, ThemeOptions};
use scenes::Scene;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
usage:
  spike run <scene> [--theme light|dark] [--width W --height H]
  spike measure <scene> [--steps N] [--hover] [--theme light|dark] [--width W --height H]
  spike shot <scene> <out.png> [--theme light|dark] [--width W --height H]
  spike list";

/// Options shared by every command. Sizes are CSS px (GPUI logical pixels).
#[derive(Clone, Copy)]
pub struct Options {
    pub theme: ThemeName,
    pub width: f32,
    pub height: f32,
    pub steps: usize,
    /// `measure --hover`: sweep the pointer over the scene instead of scrolling it.
    pub hover: bool,
}

enum Command {
    Run,
    Measure,
    Shot(PathBuf),
    List,
}

fn parse(args: &[String]) -> Result<(Command, Option<&'static Scene>, Options), String> {
    let mut options =
        Options { theme: ThemeName::Light, width: 1200., height: 800., steps: measure::DEFAULT_STEPS, hover: false };
    let mut positional = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = |flag: &str| iter.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
        match arg.as_str() {
            "--theme" => {
                let name = value("--theme")?;
                options.theme = ThemeName::parse(&name).ok_or_else(|| format!("unknown theme `{name}`"))?;
            }
            "--width" => options.width = number(&value("--width")?, "--width")?,
            "--height" => options.height = number(&value("--height")?, "--height")?,
            "--steps" => options.steps = number(&value("--steps")?, "--steps")?,
            "--hover" => options.hover = true,
            flag if flag.starts_with("--") => return Err(format!("unknown flag `{flag}`")),
            _ => positional.push(arg.as_str()),
        }
    }
    let scene = |name: Option<&&str>| {
        let name = name.ok_or("missing <scene>")?;
        scenes::find(name).ok_or_else(|| {
            let known: Vec<_> = scenes::SCENES.iter().map(|s| s.name).collect();
            format!("unknown scene `{name}` (known: {})", known.join(", "))
        })
    };
    let (command, scene, expected) = match positional.first().copied() {
        Some("run") => (Command::Run, Some(scene(positional.get(1))?), 2),
        Some("measure") => (Command::Measure, Some(scene(positional.get(1))?), 2),
        Some("shot") => {
            let out = positional.get(2).ok_or("missing <out.png>")?;
            (Command::Shot(PathBuf::from(out)), Some(scene(positional.get(1))?), 3)
        }
        Some("list") => (Command::List, None, 1),
        Some(other) => return Err(format!("unknown command `{other}`")),
        None => return Err("missing command".into()),
    };
    if positional.len() > expected {
        return Err(format!("unexpected argument `{}`", positional[expected]));
    }
    Ok((command, scene, options))
}

fn number<T: std::str::FromStr>(text: &str, flag: &str) -> Result<T, String> {
    text.parse().map_err(|_| format!("{flag}: `{text}` is not a number"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, scene, options) = match parse(&args) {
        Ok(parsed) => parsed,
        Err(message) => {
            eprintln!("spike: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match (command, scene) {
        (Command::List, _) => {
            for scene in scenes::SCENES {
                println!("{:<10} {}", scene.name, scene.about);
            }
            ExitCode::SUCCESS
        }
        (Command::Run, Some(scene)) => {
            run(scene, options);
            ExitCode::SUCCESS
        }
        (Command::Measure, Some(scene)) => measure::measure(scene, options),
        (Command::Shot(out), Some(scene)) => shot(scene, options, &out),
        (_, None) => unreachable!("parse returns a scene for scene commands"),
    }
}

#[cfg(feature = "shot")]
fn shot(scene: &'static Scene, options: Options, out: &std::path::Path) -> ExitCode {
    match shot::shot(scene, options, out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("spike shot: {err:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "shot"))]
fn shot(_: &'static Scene, _: Options, _: &std::path::Path) -> ExitCode {
    eprintln!("spike shot: built without the `shot` feature (it needs gpui's test-support); rebuild with default features");
    ExitCode::FAILURE
}

fn run(scene: &'static Scene, options: Options) {
    gpui_platform::application().with_assets(horizon::Assets).with_quit_mode(gpui::QuitMode::LastWindowClosed).run(move |cx| {
        Theme::init(ThemeOptions::new(options.theme), cx);
        open_scene_window(scene, options, cx);
    });
}

/// Opens a real window with the scene inside [`Root`], centred on the rightmost display and without taking focus or
/// activating the app: spike windows run while someone keeps working on the other screens.
pub fn open_scene_window(scene: &'static Scene, options: Options, cx: &mut App) -> WindowHandle<Root> {
    let display = cx.displays().into_iter().max_by(|a, b| a.bounds().origin.x.partial_cmp(&b.bounds().origin.x).unwrap_or(std::cmp::Ordering::Equal));
    let bounds = Bounds::centered(display.as_ref().map(|d| d.id()), size(px(options.width), px(options.height)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id: display.map(|d| d.id()),
            titlebar: Some(TitlebarOptions {
                title: Some(format!("spike: {} ({})", scene.name, options.theme.as_str()).into()),
                ..Default::default()
            }),
            focus: false,
            ..Default::default()
        },
        |window, cx| Root::new(scene, window, cx),
    )
    .expect("open scene window")
}

/// Window root: canvas background and the base text style (sans font, `base` size, `fg`) every scene inherits.
pub struct Root {
    scene: AnyView,
}

impl Root {
    pub fn new(scene: &'static Scene, window: &mut Window, cx: &mut App) -> gpui::Entity<Self> {
        let scene = (scene.build)(window, cx);
        cx.new(|_| Root { scene })
    }
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .size_full()
            .bg(theme.color.canvas)
            .font_family(theme.font.sans.clone())
            .text_color(theme.color.fg)
            .text_size(px(theme.text.base.size))
            .line_height(px(theme.text.base.line_height))
            .child(self.scene.clone())
    }
}
