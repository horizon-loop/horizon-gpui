//! `kitchensink`: the HorizonUI gallery app (glass window, sidebar of sections) plus the check-loop tooling: `run`,
//! `measure`, `shot`, `list`. See README.md and `skills/horizon-gpui/references/kitchensink.md`.

// Sections share their stories' fixtures and builders by including the same files with `#[path]`.
#![allow(clippy::duplicate_mod)]

mod app;
mod benches;
mod glass_panel;
mod measure;
mod registry;
mod sections;
#[cfg(feature = "shot")]
mod shot;
mod stories;

use benches::Bench;
use gpui::{AnyView, App, AppContext, Context, IntoElement, Render, TitlebarOptions, Window, WindowBounds, WindowOptions};
use horizon_core::infra::window_root;
use horizon_core::{Scale, ThemeName, ThemeOptions};
use registry::{ElementFn, Section, Story};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
usage:
  kitchensink run [<section|bench|Comp/Story>] [--theme light|dark] [--scale small|regular|large] [--opaque] [--panel-glass] [--width W --height H]
  kitchensink measure <section|bench|Comp/Story|app-*> [--hover | --click X,Y [--type TEXT] | --drag X,Y,DX,DY] [--steps N] [--theme ..] [--opaque] [--panel-glass] [--focused] [--width W --height H]
  kitchensink measure --all [--steps N] [--theme ..] [--focused]
  kitchensink shot <Comp/Story|section|bench> <out.png> [--theme ..] [--scale ..] [--panel-glass] [--width W --height H]
  kitchensink list";

/// Shell-level measurements (no section content involved beyond the default page).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShellBench {
    /// Pointer sweep over the sidebar rows.
    Sidebar,
    /// One section switch per frame, cycling through every section (first visits build the page).
    Switch,
    /// Glass on/off at runtime, every few frames.
    Glass,
}

pub const SHELL_BENCHES: &[(&str, ShellBench, &str)] = &[
    ("app-sidebar", ShellBench::Sidebar, "pointer sweep over the sidebar (hover)"),
    ("app-switch", ShellBench::Switch, "one section switch per frame, cycling every section"),
    ("app-glass", ShellBench::Glass, "glass on/off at runtime (blur + theme fills)"),
];

/// What a command acts on.
#[derive(Clone, Copy)]
pub enum Target {
    Section(&'static Section),
    Bench(&'static Bench),
    Story(&'static Story),
    Shell(ShellBench),
}

impl Target {
    fn find(name: &str) -> Result<Self, String> {
        if let Some(section) = sections::find(name) {
            return Ok(Target::Section(section));
        }
        if let Some(bench) = benches::find(name) {
            return Ok(Target::Bench(bench));
        }
        if let Some(story) = stories::find(name) {
            return Ok(Target::Story(story));
        }
        if let Some(&(_, shell, _)) = SHELL_BENCHES.iter().find(|(id, _, _)| *id == name) {
            return Ok(Target::Shell(shell));
        }
        Err(format!("unknown target `{name}` (see `kitchensink list`)"))
    }

    pub fn name(&self) -> String {
        match self {
            Target::Section(section) => section.id.into(),
            Target::Bench(bench) => bench.name.into(),
            Target::Story(story) => format!("{}/{}", story.component, story.story),
            Target::Shell(shell) => SHELL_BENCHES.iter().find(|(_, s, _)| s == shell).map_or("app", |(id, _, _)| id).into(),
        }
    }

    /// The section shown, for shell targets.
    pub fn section(&self) -> Option<&'static Section> {
        match self {
            Target::Section(section) => Some(section),
            Target::Shell(_) => sections::all().next(),
            _ => None,
        }
    }

    /// Window size in CSS px: the story box for stories, else 1200 x 800; `--width/--height` override.
    pub fn size(&self, options: &Options) -> (f32, f32) {
        let (width, height) = match self {
            Target::Story(story) => (story.width, story.height),
            _ => (1200., 800.),
        };
        (options.width.unwrap_or(width), options.height.unwrap_or(height))
    }
}

/// Options shared by every command. Sizes are CSS px (GPUI logical pixels).
#[derive(Clone, Copy)]
pub struct Options {
    pub theme: ThemeName,
    /// `--scale`: the whole-UI size every command starts with (default regular).
    pub scale: Scale,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub steps: usize,
    /// `measure --hover`: sweep the pointer over the target instead of scrolling it.
    pub hover: bool,
    /// `measure --click X,Y`: press (down + up) at this window point (CSS px) every few frames instead of scrolling.
    pub click: Option<(f32, f32)>,
    /// `measure --click X,Y --type TEXT`: one press, then TEXT typed one keystroke per frame and backspaced away.
    pub type_text: Option<&'static str>,
    /// `measure --drag X,Y,DX,DY`: press at X,Y, drag towards X+DX,Y+DY and back one move per frame, release.
    pub drag: Option<(f32, f32, f32, f32)>,
    /// Shell windows: glass (blurred, translucent fills; default) or `--opaque`.
    pub glass: bool,
    /// `--panel-glass`: translucent floating panels (`ThemeOptions::panel_glass`), in every window, headless shots
    /// included (a panel shows the app under it; only window glass needs a desktop).
    pub panel_glass: bool,
    /// `measure --focused`: activate the app and focus the window (takes the keyboard). macOS runs an inactive
    /// background app ~2.5x slower at times; a focused window measures what someone using the app gets.
    pub focused: bool,
}

impl Options {
    /// The theme every command starts with. Plain windows (benches, stories) and headless shots are never glass.
    /// `DarkTheme` stories are always dark, like the web ones (they wrap themselves in a dark `HorizonProvider`).
    pub fn theme_options(&self, target: &Target, headless: bool) -> ThemeOptions {
        let shell = matches!(target, Target::Section(_) | Target::Shell(_));
        let theme = match target {
            Target::Story(story) if story.story == "DarkTheme" => ThemeName::Dark,
            _ => self.theme,
        };
        ThemeOptions::new(theme).scale(self.scale).glass(self.glass && shell && !headless).panel_glass(self.panel_glass)
    }
}

enum Command {
    Run(Target),
    Measure(Target),
    MeasureAll,
    Shot(Target, PathBuf),
    List,
}

fn parse(args: &[String]) -> Result<(Command, Options), String> {
    let mut options = Options {
        theme: ThemeName::Light,
        scale: Scale::Regular,
        width: None,
        height: None,
        steps: measure::DEFAULT_STEPS,
        hover: false,
        click: None,
        type_text: None,
        drag: None,
        glass: true,
        panel_glass: false,
        focused: false,
    };
    let mut all = false;
    let mut positional = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = |flag: &str| iter.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
        match arg.as_str() {
            "--theme" => {
                let name = value("--theme")?;
                options.theme = ThemeName::parse(&name).ok_or_else(|| format!("unknown theme `{name}`"))?;
            }
            "--scale" => {
                let name = value("--scale")?;
                options.scale = Scale::parse(&name).ok_or_else(|| format!("unknown scale `{name}`"))?;
            }
            "--width" => options.width = Some(number(&value("--width")?, "--width")?),
            "--height" => options.height = Some(number(&value("--height")?, "--height")?),
            "--steps" => options.steps = number(&value("--steps")?, "--steps")?,
            "--hover" => options.hover = true,
            "--click" => {
                let text = value("--click")?;
                let (x, y) = text.split_once(',').ok_or_else(|| format!("--click: `{text}` is not X,Y"))?;
                options.click = Some((number(x.trim(), "--click")?, number(y.trim(), "--click")?));
            }
            // Leaked once per process: `Options` stays `Copy`.
            "--type" => options.type_text = Some(value("--type")?.leak()),
            "--drag" => {
                let text = value("--drag")?;
                let parts: Vec<&str> = text.split(',').map(str::trim).collect();
                let [x, y, dx, dy] = parts[..] else { return Err(format!("--drag: `{text}` is not X,Y,DX,DY")) };
                options.drag = Some((number(x, "--drag")?, number(y, "--drag")?, number(dx, "--drag")?, number(dy, "--drag")?));
            }
            "--opaque" => options.glass = false,
            "--panel-glass" => options.panel_glass = true,
            "--focused" => options.focused = true,
            "--all" => all = true,
            flag if flag.starts_with("--") => return Err(format!("unknown flag `{flag}`")),
            _ => positional.push(arg.as_str()),
        }
    }
    let target = |name: Option<&&str>| Target::find(name.ok_or("missing target")?);
    let (command, expected) = match positional.first().copied() {
        Some("run") => {
            let target = match positional.get(1) {
                Some(name) => Target::find(name)?,
                None => Target::Section(sections::all().next().ok_or("no sections compiled in")?),
            };
            (Command::Run(target), 2)
        }
        Some("measure") if all => (Command::MeasureAll, 1),
        Some("measure") => (Command::Measure(target(positional.get(1))?), 2),
        Some("shot") => {
            let out = positional.get(2).ok_or("missing <out.png>")?;
            (Command::Shot(target(positional.get(1))?, PathBuf::from(out)), 3)
        }
        Some("list") => (Command::List, 1),
        Some(other) => return Err(format!("unknown command `{other}`")),
        None => return Err("missing command".into()),
    };
    if positional.len() > expected {
        return Err(format!("unexpected argument `{}`", positional[expected]));
    }
    if options.type_text.is_some() && options.click.is_none() {
        return Err("--type needs --click X,Y (the press that focuses the text input)".into());
    }
    if options.drag.is_some() && (options.click.is_some() || options.hover) {
        return Err("--drag excludes --click and --hover".into());
    }
    Ok((command, options))
}

fn number<T: std::str::FromStr>(text: &str, flag: &str) -> Result<T, String> {
    text.parse().map_err(|_| format!("{flag}: `{text}` is not a number"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, options) = match parse(&args) {
        Ok(parsed) => parsed,
        Err(message) => {
            eprintln!("kitchensink: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match command {
        Command::List => {
            list();
            ExitCode::SUCCESS
        }
        Command::Run(target) => {
            run(target, options);
            ExitCode::SUCCESS
        }
        Command::Measure(target) => measure::measure(target, options),
        Command::MeasureAll => measure::measure_all(options),
        Command::Shot(target, out) => shot(target, options, &out),
    }
}

fn list() {
    println!("sections (run / measure / shot <id>):");
    for category in sections::CATEGORIES {
        for section in category.sections {
            println!("  {:<22} {} / {}", section.id, category.title, section.title);
        }
    }
    println!("benches:");
    for bench in benches::BENCHES {
        println!("  {:<22} {}", bench.name, bench.about);
    }
    println!("app shell (measure):");
    for (id, _, about) in SHELL_BENCHES {
        println!("  {id:<22} {about}");
    }
    println!("stories (shot <Comp/Story>, web box size):");
    for story in stories::all() {
        println!("  {:<40} {} x {}", format!("{}/{}", story.component, story.story), story.width, story.height);
    }
}

#[cfg(feature = "shot")]
fn shot(target: Target, options: Options, out: &std::path::Path) -> ExitCode {
    match shot::shot(target, options, out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("kitchensink shot: {err:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "shot"))]
fn shot(_: Target, _: Options, _: &std::path::Path) -> ExitCode {
    eprintln!("kitchensink shot: built without the `shot` feature (it needs gpui's test-support); add `--features shot`");
    ExitCode::FAILURE
}

/// App setup shared by `run`, `measure` and `shot`: bundled fonts, the theme, gpui-base and the overlay host.
pub fn init(theme: ThemeOptions, cx: &mut App) {
    horizon_core::infra::init(theme, cx);
    #[cfg(feature = "agents")]
    horizon_agents::init(cx);
}

fn run(target: Target, options: Options) {
    gpui_platform::application()
        .with_assets(horizon_core::Assets)
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(move |cx| {
            init(options.theme_options(&target, false), cx);
            open(target, &options, cx);
        });
}

/// An open target window: the handle, plus the shell entity for shell targets.
pub struct Opened {
    pub window: gpui::AnyWindowHandle,
    pub shell: Option<gpui::Entity<app::KitchenSink>>,
}

/// Opens `target` in a real window on the side display ([`app::side_bounds`]), without focus.
pub fn open(target: Target, options: &Options, cx: &mut App) -> Opened {
    let (width, height) = target.size(options);
    match target {
        Target::Section(_) | Target::Shell(_) => {
            let section = target.section().expect("shell targets have a section");
            let (window, shell) = app::open_shell(section, width, height, cx);
            Opened { window, shell: Some(shell) }
        }
        Target::Bench(bench) => {
            let window = open_plain(&format!("kitchensink: {}", bench.name), width, height, cx, |window, cx| (bench.build)(window, cx));
            Opened { window: window.into(), shell: None }
        }
        Target::Story(story) => {
            let name = target.name();
            let window = open_plain(&format!("kitchensink: {name}"), width, height, cx, |window, cx| story_view(story, window, cx));
            Opened { window: window.into(), shell: None }
        }
    }
}

/// A plain window (benches, stories): system title bar, opaque, the content view inside
/// `horizon_core::infra::window_root` (canvas fill, base text style, overlay host).
fn open_plain(
    title: &str,
    width: f32,
    height: f32,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> AnyView,
) -> gpui::WindowHandle<gpui_base::Root> {
    let (display_id, bounds) = app::side_bounds(width, height, cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id,
            titlebar: Some(TitlebarOptions { title: Some(title.to_owned().into()), ..Default::default() }),
            focus: false,
            ..Default::default()
        },
        |window, cx| {
            let content = build(window, cx);
            window_root(content, window, cx)
        },
    )
    .expect("open window")
}

/// A story as a view: its render closure, built once.
pub fn story_view(story: &'static Story, window: &mut Window, cx: &mut App) -> AnyView {
    let render = (story.build)(window, cx);
    cx.new(|_| StoryView(render)).into()
}

struct StoryView(ElementFn);

impl Render for StoryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.0)(window, cx)
    }
}
