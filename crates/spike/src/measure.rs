//! `spike measure`: frame cost of a scene in a real window, from GPUI's own frame profiler.
//!
//! 1. Open the scene in a real window on the rightmost display, without focus (the macOS platform, display link,
//!    Metal presentation).
//! 2. Settle for 1 s (window open, fonts, first frames).
//! 3. Idle for 2 s with nothing changing and count the frames GPUI draws: `idle_frames_per_s`.
//! 4. Scroll: one precise (trackpad-style) wheel event of 30 px per display frame, delivered from GPUI's own frame
//!    callback (`Window::on_next_frame`), so the event lands right before the draw of the same vsync, exactly once
//!    per frame, at the display's rate. The script goes [`LEG`] steps down and back up (1,800 px each way) so short
//!    scenes keep scrolling.
//! 5. Every `Window::draw` in the scroll phase is a sample. Samples are `FrameTiming::draw_duration` from
//!    `gpui::profiler::FrameTimingCollector`: the same per-frame `Window::draw` duration GPUI's debug frame overlay
//!    records, which is what GPUIX's `getDebugFrameOverlayStats` reports. Percentiles use the overlay's
//!    nearest-rank rule (`sorted[(n - 1) * p / 100]`), so the numbers compare one to one with the GPUIX baselines.

use crate::Options;
use crate::scenes::Scene;
use gpui::profiler::{FrameEvent, FrameTimingCollector, set_trace_enabled};
use gpui::{
    AnyWindowHandle, App, AsyncApp, Modifiers, MouseMoveEvent, PlatformInput, Pixels, Point, ScrollDelta,
    ScrollWheelEvent, TouchPhase, Window, WindowId, point, px,
};
use horizon::{Theme, ThemeOptions};
use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

pub const DEFAULT_STEPS: usize = 240;
/// Wheel delta per frame in px (GPUIX's perf script used 30 px per 16 ms wheel event).
const STEP_PX: f32 = 30.;
/// Steps per direction before the script reverses.
const LEG: usize = 60;
const SETTLE: Duration = Duration::from_secs(1);
const IDLE: Duration = Duration::from_secs(2);

pub fn measure(scene: &'static Scene, options: Options) -> ExitCode {
    let status = Rc::new(Cell::new(ExitCode::FAILURE));
    let result = status.clone();
    gpui_platform::application().with_assets(horizon::Assets).run(move |cx| {
        Theme::init(ThemeOptions::new(options.theme), cx);
        let window: AnyWindowHandle = crate::open_scene_window(scene, options, cx).into();
        cx.spawn(async move |cx| {
            match script(scene, options, window, cx).await {
                Ok(json) => {
                    println!("{json}");
                    status.set(ExitCode::SUCCESS);
                }
                Err(err) => eprintln!("spike measure: {err:#}"),
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    result.get()
}

async fn script(
    scene: &'static Scene,
    options: Options,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> anyhow::Result<String> {
    set_trace_enabled(true);
    let window_id = window.window_id();
    let executor = cx.background_executor().clone();
    let timer = |duration| executor.timer(duration);

    timer(SETTLE).await;
    let (viewport, scale, active) =
        window.update(cx, |_, w, _| (w.viewport_size(), w.scale_factor(), w.is_window_active()))?;
    if !active {
        eprintln!("spike measure: warning: the window is not active; GPUI throttles inactive windows' frame callbacks");
    }

    let mut collector = FrameTimingCollector::new();
    timer(IDLE).await;
    let idle_frames = draws(collector.collect_unseen(), window_id).count();

    let done = Rc::new(Cell::new(false));
    let at = (scene.scroll_at)(viewport);
    let (mode, script_line) = if options.hover {
        let sweep = Rc::new(Sweep { x: at.x, height: viewport.height, steps: options.steps, step: Cell::new(0), done: done.clone() });
        window.update(cx, |_, w, _| w.on_next_frame(move |w, cx| sweep_tick(w, cx, sweep)))?;
        ("hover", format!("{} pointer moves sweeping y 15%-85%-15% at x {}", options.steps, f32::from(at.x)))
    } else {
        let wheel = Rc::new(Wheel { at, steps: options.steps, step: Cell::new(0), done: done.clone() });
        window.update(cx, |_, w, _| w.on_next_frame(move |w, cx| tick(w, cx, wheel)))?;
        ("scroll", format!("{} steps of {STEP_PX} px", options.steps))
    };
    while !done.get() {
        timer(Duration::from_millis(20)).await;
    }
    // The last event's frame draws on the next vsync.
    timer(Duration::from_millis(100)).await;
    let events = collector.collect_unseen();
    set_trace_enabled(false);
    let samples = sorted_ms(draws(events.clone(), window_id));
    let presents = sorted_ms(events.into_iter().filter_map(|event| match event {
        FrameEvent::Present(timing) if timing.window_id == window_id => Some(timing.present_duration()),
        _ => None,
    }));
    let pct = |values: &[f64], p: usize| values.get(values.len().saturating_sub(1) * p / 100).copied();

    eprintln!(
        "spike measure: {script_line}, window {}x{} @{scale}x, {} draws while {mode}ing, {idle_frames} while idle; present (platform draw call, incl. drawable wait) p50 {} ms, p99 {} ms",
        f32::from(viewport.width),
        f32::from(viewport.height),
        samples.len(),
        ms(pct(&presents, 50)),
        ms(pct(&presents, 99)),
    );
    let draw = |p: usize| pct(&samples, p);
    Ok(format!(
        r#"{{"scene":"{}","mode":"{mode}","frames":{},"p50_ms":{},"p90_ms":{},"p99_ms":{},"max_ms":{},"idle_frames_per_s":{}}}"#,
        scene.name,
        samples.len(),
        ms(draw(50)),
        ms(draw(90)),
        ms(draw(99)),
        ms(samples.last().copied()),
        round2(idle_frames as f64 / IDLE.as_secs_f64()),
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

struct Wheel {
    at: Point<Pixels>,
    steps: usize,
    step: Cell<usize>,
    done: Rc<Cell<bool>>,
}

/// One wheel event, then re-arm for the next frame. Runs inside GPUI's frame callback, before that frame's draw.
fn tick(window: &mut Window, cx: &mut App, wheel: Rc<Wheel>) {
    let step = wheel.step.get();
    if step == wheel.steps {
        wheel.done.set(true);
        return;
    }
    wheel.step.set(step + 1);
    // Negative y scrolls content up (moves down the page).
    let dy = if (step / LEG).is_multiple_of(2) { -STEP_PX } else { STEP_PX };
    window.dispatch_event(
        PlatformInput::ScrollWheel(ScrollWheelEvent {
            position: wheel.at,
            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
        }),
        cx,
    );
    window.on_next_frame(move |w, cx| tick(w, cx, wheel));
}

/// `--hover`: the pointer path. No wheel events, so the frames drawn are the ones pointer moves cause (`.hover()`
/// style changes notify the view owning the element): this isolates the hover notify and re-render cost.
struct Sweep {
    x: Pixels,
    height: Pixels,
    steps: usize,
    step: Cell<usize>,
    done: Rc<Cell<bool>>,
}

/// One pointer move per frame along `x`, y from 15% to 85% of the window height and back (a triangle wave over
/// `steps`), then re-arm for the next frame. Runs inside GPUI's frame callback, like [`tick`].
fn sweep_tick(window: &mut Window, cx: &mut App, sweep: Rc<Sweep>) {
    let step = sweep.step.get();
    if step == sweep.steps {
        sweep.done.set(true);
        return;
    }
    sweep.step.set(step + 1);
    let half = (sweep.steps / 2).max(1) as f32;
    let phase = step as f32 / half;
    let t = if phase <= 1. { phase } else { (2. - phase).max(0.) };
    let y = sweep.height * (0.15 + 0.70 * t);
    window.dispatch_event(
        PlatformInput::MouseMove(MouseMoveEvent {
            position: point(sweep.x, y),
            pressed_button: None,
            modifiers: Modifiers::default(),
        }),
        cx,
    );
    window.on_next_frame(move |w, cx| sweep_tick(w, cx, sweep));
}
