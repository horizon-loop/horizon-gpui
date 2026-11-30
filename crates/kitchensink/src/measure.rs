//! `kitchensink measure`: frame cost of a target in a real window, from GPUI's own frame profiler.
//!
//! 1. Open the target in a real window on the side display (`app::side_bounds`), without focus (the macOS platform, display link,
//!    Metal presentation). Sections open in the app shell (glass unless `--opaque`), benches and stories in a plain
//!    window.
//! 2. Settle for 1 s (window open, fonts, first frames).
//! 3. Idle for 2 s with nothing changing and count the frames GPUI draws: `idle_frames_per_s`.
//! 4. Script, one input per display frame, delivered from GPUI's own frame callback (`Window::on_next_frame`), so it
//!    lands right before the draw of the same vsync, at the display's rate:
//!    - scroll (default): one precise (trackpad-style) wheel event of 30 px; [`LEG`] steps down, then back up
//!      (1,800 px each way), so short pages keep scrolling;
//!    - hover (`--hover`, and `app-sidebar`): a pointer sweep 15% → 85% → 15% of the height (`app-sidebar`: over the
//!      sidebar's rows only, so every move can cross a row);
//!    - `app-switch`: select the next section (cycling every section; first visits build the page);
//!    - `app-glass`: glass on/off every [`GLASS_EVERY`] frames (blur view + theme fills);
//!    - click (`--click X,Y`): a left press (move, down, up) at that window point every [`CLICK_EVERY`] frames,
//!      ending after an odd number of presses, so a toggle (menu, popover, dialog trigger) is left open for the
//!      idle-after count;
//!    - type (`--click X,Y --type TEXT`): one press there, [`CLICK_EVERY`] frames for what it opened to settle, then
//!      one keystroke per frame (`Window::dispatch_keystroke`: key down, then the focused input's text input) for
//!      each character of TEXT, then one backspace per frame until it is all deleted (`--steps` is ignored). The
//!      overlay the press opened stays open for the idle-after count;
//!    - drag (`--drag X,Y,DX,DY`): move to X,Y and press the left button, then one move with the button held per
//!      frame, (DX,DY)/[`LEG`] per step towards X+DX,Y+DY and back (legs as the scroll script, `--steps` moves in
//!      all), then release where the pointer is (splitter, slider, reorder drags).
//! 5. Every `Window::draw` in the script is a sample: `FrameTiming::draw_duration` from
//!    `gpui::profiler::FrameTimingCollector`, the per-frame `Window::draw` duration GPUI's debug frame overlay
//!    records (GPUIX's `getDebugFrameOverlayStats`). Percentiles use the overlay's nearest-rank rule
//!    (`sorted[(n - 1) * p / 100]`), so numbers compare one to one with the GPUIX baselines.
//! 6. Idle again for 1 s after the script: `idle_after_frames_per_s` (nothing may keep animating after hover,
//!    scroll, a switch, a glass toggle, or with an overlay left open by `--click`).

use crate::app::{KitchenSink, SIDEBAR_W, TITLEBAR_H, blur_view_present};
use crate::{Options, SHELL_BENCHES, ShellBench, Target, benches, sections};
use gpui::profiler::{FrameEvent, FrameTimingCollector, set_trace_enabled};
use gpui::{
    AnyWindowHandle, App, AsyncApp, Entity, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, PlatformInput, Point,
    ScrollDelta, ScrollWheelEvent, Size, TouchPhase, Window, WindowId, point, px,
};
use horizon_core::ActiveTheme;
use std::cell::Cell;
use std::io::Write;
use std::process::{ExitCode, Stdio};
use std::rc::Rc;
use std::time::Duration;

pub const DEFAULT_STEPS: usize = 240;
/// Wheel delta per frame in px (GPUIX's perf script used 30 px per 16 ms wheel event).
const STEP_PX: f32 = 30.;
/// Steps per direction before the scroll script reverses.
const LEG: usize = 60;
/// `app-glass`: frames between toggles.
const GLASS_EVERY: usize = 8;
/// `--click`: frames between presses, so each press's frames are separate from the next press's.
const CLICK_EVERY: usize = 4;
const SETTLE: Duration = Duration::from_secs(1);
/// `--focused`: extra settle after activating the window (its one-off activation draw).
const FOCUS_SETTLE: Duration = Duration::from_secs(2);
const IDLE: Duration = Duration::from_secs(2);
const IDLE_AFTER: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Scroll,
    Hover,
    Switch,
    Glass,
    Click,
    Type,
    Drag,
}

impl Mode {
    fn of(target: &Target, options: &Options) -> Self {
        match target {
            Target::Shell(ShellBench::Sidebar) => Mode::Hover,
            Target::Shell(ShellBench::Switch) => Mode::Switch,
            Target::Shell(ShellBench::Glass) => Mode::Glass,
            _ if options.drag.is_some() => Mode::Drag,
            _ if options.click.is_some() && options.type_text.is_some() => Mode::Type,
            _ if options.click.is_some() => Mode::Click,
            _ if options.hover => Mode::Hover,
            _ => Mode::Scroll,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Mode::Scroll => "scroll",
            Mode::Hover => "hover",
            Mode::Switch => "switch",
            Mode::Glass => "glass",
            Mode::Click => "click",
            Mode::Type => "type",
            Mode::Drag => "drag",
        }
    }
}

/// Where the script points, in window coordinates: the `--click` / `--drag` point, else over the target's scroll
/// container.
fn aim(target: &Target, options: &Options, viewport: Size<Pixels>) -> Point<Pixels> {
    if let Some((x, y)) = options.click.or(options.drag.map(|(x, y, _, _)| (x, y))) {
        return point(px(x), px(y));
    }
    let content = point(px(SIDEBAR_W) + (viewport.width - px(SIDEBAR_W)) / 2., (viewport.height + px(TITLEBAR_H)) / 2.);
    match target {
        Target::Section(_) => content,
        Target::Shell(ShellBench::Sidebar) => point(px(SIDEBAR_W / 2.), viewport.height / 2.),
        Target::Shell(_) => content,
        Target::Bench(bench) => (bench.scroll_at)(viewport),
        Target::Story(_) => benches::centre(viewport),
    }
}

/// The hover sweep's top and bottom y: 15% to 85% of the window, or the sidebar's rows for `app-sidebar`.
fn sweep_range(target: &Target, height: Pixels) -> (Pixels, Pixels) {
    if let Target::Shell(ShellBench::Sidebar) = target {
        // Group label rows are ~34 px, section rows 30 px (`app::Sidebar::item`).
        let groups = sections::CATEGORIES.iter().filter(|category| !category.sections.is_empty()).count();
        let rows = px(groups as f32 * 34. + sections::all().count() as f32 * 30.);
        return (px(TITLEBAR_H + 4.), (px(TITLEBAR_H) + rows).min(height - px(8.)));
    }
    (height * 0.15, height * 0.85)
}

pub fn measure(target: Target, options: Options) -> ExitCode {
    let status = Rc::new(Cell::new(ExitCode::FAILURE));
    let result = status.clone();
    gpui_platform::application().with_assets(horizon_core::Assets).run(move |cx| {
        crate::init(options.theme_options(&target, false), cx);
        let opened = crate::open(target, &options, cx);
        cx.spawn(async move |cx| {
            match script(target, options, opened.window, opened.shell, cx).await {
                Ok(json) => {
                    println!("{json}");
                    status.set(ExitCode::SUCCESS);
                }
                Err(err) => eprintln!("kitchensink measure: {err:#}"),
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    result.get()
}

async fn script(
    target: Target,
    options: Options,
    window: AnyWindowHandle,
    shell: Option<Entity<KitchenSink>>,
    cx: &mut AsyncApp,
) -> anyhow::Result<String> {
    set_trace_enabled(true);
    let window_id = window.window_id();
    let executor = cx.background_executor().clone();
    let timer = |duration| executor.timer(duration);

    if options.focused {
        cx.update(|cx| cx.activate(true));
        window.update(cx, |_, w, _| w.activate_window())?;
        // Activation draws the window once more, up to ~2 s later (key-window state reaching AppKit); let it land
        // before the idle count.
        timer(FOCUS_SETTLE).await;
    }
    timer(SETTLE).await;
    let (viewport, scale, active, blur_at_open) = window.update(cx, |_, w, _| {
        (w.viewport_size(), w.scale_factor(), w.is_window_active(), blur_view_present(w).map(|(blur, _)| blur))
    })?;
    if !active {
        eprintln!(
            "kitchensink measure: note: the window is not active (by design); frame callbacks still run at the display rate"
        );
    }

    let mut collector = FrameTimingCollector::new();
    timer(IDLE).await;
    let idle_frames = draws(collector.collect_unseen(), window_id).count();

    let mode = Mode::of(&target, &options);
    let at = aim(&target, &options, viewport);
    let keys = options.type_text.map(typing).unwrap_or_default();
    let steps = match mode {
        Mode::Type => CLICK_EVERY + keys.len(),
        // The press, then `--steps` moves.
        Mode::Drag => 1 + options.steps,
        _ => options.steps,
    };
    let done = Rc::new(Cell::new(false));
    let driver = Rc::new(Driver {
        mode,
        at,
        sweep: sweep_range(&target, viewport.height),
        steps,
        step: Cell::new(0),
        done: done.clone(),
        shell,
        glass_checks: Cell::new((0, 0)),
        presses: Cell::new(0),
        keys,
        drag_by: options.drag.map_or(Point::default(), |(_, _, dx, dy)| point(px(dx), px(dy))),
        pointer: Cell::new(at),
    });
    let checks = driver.clone();
    window.update(cx, |_, w, _| w.on_next_frame(move |w, cx| tick(w, cx, driver)))?;
    while !done.get() {
        timer(Duration::from_millis(20)).await;
    }
    // The last event's frame draws on the next vsync.
    timer(Duration::from_millis(100)).await;
    let events = collector.collect_unseen();
    timer(IDLE_AFTER).await;
    let idle_after = draws(collector.collect_unseen(), window_id).count();
    set_trace_enabled(false);

    let samples = sorted_ms(draws(events.clone(), window_id));
    let presents = sorted_ms(events.into_iter().filter_map(|event| match event {
        FrameEvent::Present(timing) if timing.window_id == window_id => Some(timing.present_duration()),
        _ => None,
    }));
    let pct = |values: &[f64], p: usize| values.get(values.len().saturating_sub(1) * p / 100).copied();
    let glass = window.update(cx, |_, _, cx| cx.theme().glass)?;
    let (matched, toggles) = checks.glass_checks.get();
    let json_bool = |value: Option<bool>| value.map_or("null".to_owned(), |v| v.to_string());

    eprintln!(
        "kitchensink measure: {}: {} {} steps at ({}, {}), window {}x{} @{scale}x{}, {} draws, {idle_frames} idle before, {idle_after} after; present p50 {} ms, p99 {} ms; AppKit blur view at open: {}{}",
        target.name(),
        mode.as_str(),
        steps,
        f32::from(at.x),
        f32::from(at.y),
        f32::from(viewport.width),
        f32::from(viewport.height),
        if glass { " glass" } else { "" },
        samples.len(),
        ms(pct(&presents, 50)),
        ms(pct(&presents, 99)),
        json_bool(blur_at_open),
        if mode == Mode::Glass { format!("; {toggles} glass toggles, AppKit state (blur view + non-opaque window) matched {matched}") } else { String::new() },
    );
    let section = target.section().map_or_else(|| "null".into(), |section| format!(r#""{}""#, section.id));
    let extra = match mode {
        Mode::Glass => format!(r#","glass_toggles_verified":"{matched}/{toggles}""#),
        Mode::Click => format!(r#","presses":{}"#, checks.presses.get()),
        Mode::Type => format!(r#","presses":{},"keys":{}"#, checks.presses.get(), checks.keys.len()),
        _ => String::new(),
    };
    let draw = |p: usize| pct(&samples, p);
    Ok(format!(
        r#"{{"scene":"{}","section":{section},"mode":"{}","frames":{},"p50_ms":{},"p90_ms":{},"p99_ms":{},"max_ms":{},"idle_frames_per_s":{},"idle_after_frames_per_s":{},"blur_view":{}{extra}}}"#,
        target.name(),
        mode.as_str(),
        samples.len(),
        ms(draw(50)),
        ms(draw(90)),
        ms(draw(99)),
        ms(samples.last().copied()),
        round2(idle_frames as f64 / IDLE.as_secs_f64()),
        round2(idle_after as f64 / IDLE_AFTER.as_secs_f64()),
        json_bool(blur_at_open),
    ))
}

fn sorted_ms(durations: impl Iterator<Item = Duration>) -> Vec<f64> {
    let mut values: Vec<f64> = durations.map(|d| d.as_secs_f64() * 1000.).collect();
    values.sort_unstable_by(f64::total_cmp);
    values
}

fn draws(events: Vec<FrameEvent>, window: WindowId) -> impl Iterator<Item = Duration> {
    events.into_iter().filter_map(move |event| match event {
        FrameEvent::Draw(timing) if timing.window_id == window => Some(timing.draw_duration()),
        _ => None,
    })
}

fn round2(value: f64) -> f64 {
    (value * 100.).round() / 100.
}

fn ms(value: Option<f64>) -> String {
    value.map_or_else(|| "null".into(), |v| round2(v).to_string())
}

struct Driver {
    mode: Mode,
    at: Point<Pixels>,
    /// Hover sweep: top and bottom y.
    sweep: (Pixels, Pixels),
    steps: usize,
    step: Cell<usize>,
    done: Rc<Cell<bool>>,
    shell: Option<Entity<KitchenSink>>,
    /// `app-glass`: (toggles whose AppKit state matched, toggles).
    glass_checks: Cell<(usize, usize)>,
    /// `--click`: presses sent.
    presses: Cell<usize>,
    /// `--type`: the keystrokes after the press (TEXT, then as many backspaces).
    keys: Vec<Keystroke>,
    /// `--drag`: the full leg (DX, DY).
    drag_by: Point<Pixels>,
    /// `--drag`: where the pointer is now (the release point).
    pointer: Cell<Point<Pixels>>,
}

/// `--type TEXT`: one keystroke per character (shift for upper case), then one backspace per character.
fn typing(text: &str) -> Vec<Keystroke> {
    let chars = text.chars().map(|ch| {
        let key = match ch {
            ' ' => "space".to_owned(),
            ch => ch.to_lowercase().collect(),
        };
        let modifiers = Modifiers { shift: ch.is_uppercase(), ..Modifiers::default() };
        Keystroke { modifiers, key, key_char: Some(ch.to_string()) }
    });
    let backspace = Keystroke::parse("backspace").expect("static keystroke");
    let count = text.chars().count();
    chars.chain(std::iter::repeat_n(backspace, count)).collect()
}

/// One scripted input, then re-arm for the next frame. Runs inside GPUI's frame callback, before that frame's draw.
fn tick(window: &mut Window, cx: &mut App, driver: Rc<Driver>) {
    let step = driver.step.get();
    if step >= driver.steps {
        // `--click` ends on an odd press count: a toggled overlay stays open for the idle-after count.
        if driver.mode == Mode::Click && driver.presses.get().is_multiple_of(2) {
            press(window, cx, &driver);
            window.on_next_frame(move |w, cx| tick(w, cx, driver));
            return;
        }
        if driver.mode == Mode::Drag {
            let position = driver.pointer.get();
            let modifiers = Modifiers::default();
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers, click_count: 1 }),
                cx,
            );
        }
        driver.done.set(true);
        return;
    }
    driver.step.set(step + 1);
    match driver.mode {
        Mode::Scroll => {
            // Negative y scrolls content up (moves down the page).
            let dy = if (step / LEG).is_multiple_of(2) { -STEP_PX } else { STEP_PX };
            window.dispatch_event(
                PlatformInput::ScrollWheel(ScrollWheelEvent {
                    position: driver.at,
                    delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                    modifiers: Modifiers::default(),
                    touch_phase: TouchPhase::Moved,
                }),
                cx,
            );
        }
        Mode::Hover => {
            // A triangle wave over `steps`: the frames drawn are the ones pointer moves cause (`.hover()` style
            // changes notify the owning view), isolating the hover re-render cost.
            let half = (driver.steps / 2).max(1) as f32;
            let phase = step as f32 / half;
            let t = if phase <= 1. { phase } else { (2. - phase).max(0.) };
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position: point(driver.at.x, driver.sweep.0 + (driver.sweep.1 - driver.sweep.0) * t),
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
        }
        Mode::Switch => {
            if let Some(shell) = &driver.shell {
                let all: Vec<_> = sections::all().collect();
                let current = shell.read(cx).selected().id;
                let next = all.iter().position(|section| section.id == current).map_or(0, |ix| (ix + 1) % all.len());
                shell.update(cx, |shell, cx| shell.select(all[next], window, cx));
            }
        }
        Mode::Glass => {
            if step.is_multiple_of(GLASS_EVERY) {
                let glass = !cx.theme().glass;
                KitchenSink::set_glass(glass, window, cx);
                let (matched, toggles) = driver.glass_checks.get();
                let ok = blur_view_present(window) == Some((glass, glass)) && cx.theme().glass == glass;
                driver.glass_checks.set((matched + ok as usize, toggles + 1));
            }
        }
        Mode::Click => {
            if step.is_multiple_of(CLICK_EVERY) {
                press(window, cx, &driver);
            }
        }
        Mode::Type => {
            if step == 0 {
                press(window, cx, &driver);
            } else if let Some(keystroke) = step.checked_sub(CLICK_EVERY).and_then(|key| driver.keys.get(key)) {
                window.dispatch_keystroke(keystroke.clone(), cx);
            }
        }
        Mode::Drag => {
            let modifiers = Modifiers::default();
            if step == 0 {
                let position = driver.at;
                window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers }), cx);
                window.dispatch_event(
                    PlatformInput::MouseDown(MouseDownEvent {
                        button: MouseButton::Left,
                        position,
                        modifiers,
                        click_count: 1,
                        first_mouse: false,
                    }),
                    cx,
                );
            } else {
                // Move `step` of the script: legs of LEG moves out to (DX, DY), then back to the press point.
                let (leg, k) = ((step - 1) / LEG, (step - 1) % LEG + 1);
                let out = k as f32 / LEG as f32;
                let t = if leg.is_multiple_of(2) { out } else { 1. - out };
                let position = driver.at + driver.drag_by * t;
                driver.pointer.set(position);
                window.dispatch_event(
                    PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), modifiers }),
                    cx,
                );
            }
        }
    }
    window.on_next_frame(move |w, cx| tick(w, cx, driver));
}

/// One left click at the driver's point: move there, press, release.
fn press(window: &mut Window, cx: &mut App, driver: &Driver) {
    let position = driver.at;
    let modifiers = Modifiers::default();
    window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers }), cx);
    window.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: 1,
            first_mouse: false,
        }),
        cx,
    );
    window.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers, click_count: 1 }),
        cx,
    );
    driver.presses.set(driver.presses.get() + 1);
}

/// `measure --all`: every section (scroll, hover), every bench (scroll; `board` also hover), the app shell
/// benches, each in its own process (GPUI runs one application per process). Prints each JSON line as it lands,
/// then a table.
pub fn measure_all(options: Options) -> ExitCode {
    let mut runs: Vec<(String, bool)> = Vec::new();
    for section in sections::all() {
        runs.push((section.id.into(), false));
        runs.push((section.id.into(), true));
    }
    for bench in benches::BENCHES {
        runs.push((bench.name.into(), false));
        if bench.name == "board" {
            runs.push((bench.name.into(), true));
        }
    }
    runs.extend(SHELL_BENCHES.iter().map(|(id, _, _)| ((*id).into(), false)));

    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(err) => {
            eprintln!("kitchensink measure --all: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mut rows: Vec<(String, Option<String>)> = Vec::new();
    let mut failed = false;
    for (name, hover) in &runs {
        let mut command = std::process::Command::new(&exe);
        command.args(["measure", name, "--theme", options.theme.as_str(), "--steps", &options.steps.to_string()]);
        if *hover {
            command.arg("--hover");
        }
        if !options.glass {
            command.arg("--opaque");
        }
        if options.focused {
            command.arg("--focused");
        }
        let output = command.stderr(Stdio::inherit()).output().map(|output| {
            let json = String::from_utf8_lossy(&output.stdout).lines().rfind(|line| line.starts_with('{')).map(str::to_owned);
            (output.status.success(), json)
        });
        match output {
            Ok((true, Some(json))) => {
                println!("{json}");
                let _ = std::io::stdout().flush();
                rows.push((name.clone(), Some(json)));
            }
            Ok(_) | Err(_) => {
                failed = true;
                rows.push((name.clone(), None));
            }
        }
    }

    println!();
    println!("{:<24} {:<7} {:>6} {:>8} {:>8} {:>8} {:>8} {:>7} {:>7}  verdict", "target", "mode", "frames", "p50", "p90", "p99", "max", "idle/s", "after/s");
    for (name, json) in &rows {
        let Some(json) = json else {
            println!("{name:<24} FAILED");
            continue;
        };
        let field = |key: &str| field(json, key).unwrap_or_else(|| "-".into());
        let mode = field("mode").trim_matches('"').to_owned();
        let frames: usize = field("frames").parse().unwrap_or(0);
        let p99: f64 = field("p99_ms").parse().unwrap_or(f64::NAN);
        let idle: f64 = field("idle_frames_per_s").parse().unwrap_or(f64::NAN);
        let after: f64 = field("idle_after_frames_per_s").parse().unwrap_or(f64::NAN);
        // Budgets (skills/horizon-gpui/SKILL.md): hover p99 < 4 ms, everything else < 8.3 ms (one 120 Hz frame).
        let budget = if mode == "hover" { 4. } else { 8.3 };
        let mut verdict = Vec::new();
        if frames == 0 {
            verdict.push("ok, no draws (nothing hoverable under the sweep)".to_owned());
        } else if p99.partial_cmp(&budget) != Some(std::cmp::Ordering::Less) {
            verdict.push(if name == "stress" { "slow, as designed (validation bench)".to_owned() } else { format!("p99 >= {budget}") });
        }
        if idle != 0. || after != 0. {
            verdict.push("idle frames".to_owned());
        }
        println!(
            "{name:<24} {:<7} {:>6} {:>8} {:>8} {:>8} {:>8} {:>7} {:>7}  {}",
            mode,
            field("frames"),
            field("p50_ms"),
            field("p90_ms"),
            field("p99_ms"),
            field("max_ms"),
            field("idle_frames_per_s"),
            field("idle_after_frames_per_s"),
            if verdict.is_empty() { "ok".to_owned() } else { verdict.join(", ") },
        );
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// The raw value of `"key":value` in one of our flat JSON lines.
fn field(json: &str, key: &str) -> Option<String> {
    let start = json.find(&format!(r#""{key}":"#))? + key.len() + 3;
    let rest = &json[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    Some(rest[..end].to_owned())
}
