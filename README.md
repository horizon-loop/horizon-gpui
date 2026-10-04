# horizon-gpui

HorizonUI in plain Rust on [GPUI](https://crates.io/crates/gpui-pre): a spike to
test whether native GPUI scrolls smoothly (target: scroll draw p99 < 8.3 ms, 0 redraws while idle) and how much
correction AI agents need to write it.

```
crates/horizon/   lib: theme tokens, OKLCH colour math, depth recipes, Surface, components
crates/spike/     bin: scenes + run / measure / shot
skills/           agent skills
```

Pins: `gpui-pre =0.3.7`, `gpui-pre-platform =0.3.7` (`font-kit`, `runtime_shaders`). macOS, Rust 1.98.

## Commands

```sh
cargo check --workspace
cargo run --release -p spike -- list                                    # scene names
cargo run --release -p spike -- run <scene> [--theme light|dark] [--width W --height H]
cargo run --release -p spike -- measure <scene> [--hover] [--steps N] [--theme ..] [--width W --height H]
cargo run --release -p spike -- shot <scene> <out.png> [--theme ..] [--width W --height H]
```

Sizes are CSS px (GPUI logical pixels), default 1200 x 800. Theme defaults to `light`.

### `run`
Opens the scene in a real window on the rightmost display, without taking focus. Quits when the window closes.

### `measure`
Prints one JSON line on stdout (a human summary goes to stderr):

```json
{"scene":"hello","frames":240,"p50_ms":0.09,"p90_ms":0.13,"p99_ms":0.26,"max_ms":0.34,"idle_frames_per_s":0}
```

1. Opens the scene in a real window on the rightmost display, without focus or app activation (so it never steals
   the keyboard from whoever is working), settles 1 s. GPUI warns that the window is inactive; frame callbacks still
   fire at the display rate (verified: 240 draws for 240 steps).
2. **Idle:** counts the frames GPUI draws over 2 s with nothing changing: `idle_frames_per_s`. Must be 0 unless the
   scene runs an animation.
3. **Scroll:** sends one precise (trackpad-style) 30 px wheel event per display frame, `--steps` times (default 240),
   alternating 60 steps down and 60 up, at the scene's `scroll_at` point (over its scroll container). Events are
   dispatched from GPUI's own next-frame callback, so each lands just before the draw of the same vsync.
4. **Samples:** every `Window::draw` of that window during the scroll, from GPUI's profiler
   (`gpui::profiler::FrameTimingCollector`, `FrameTiming::draw_duration`). That is the same number GPUI's debug frame
   overlay records and GPUIX's `getDebugFrameOverlayStats` reports, and percentiles use the overlay's nearest-rank
   rule, so results compare one to one with the GPUIX baselines (scroll p90 15.1 ms, p99 28-30 ms). `frames` is the
   number of draws; it should equal `--steps` (one draw per wheel event).

`--hover` replaces the wheel script with one pointer move per frame, sweeping vertically (15% → 85% → 15% of the
height) at the scene's `scroll_at.x`. It isolates the cost of hover re-renders (`.hover()` notifies the owning view);
`frames` counts only the draws hover changes cause. The JSON carries `"mode":"scroll"` or `"mode":"hover"`.

Spike windows always open on the rightmost display (here a 60 Hz @2x monitor), so its scale factor applies (the
stderr line prints it). Never add `cx.activate`, `activate_window` or `focus: true` to spike code.

Validation: `measure stress` (5,000 unvirtualized rows) reports ~12 ms p50 against ~0.1 ms for `hello`; a scene that
calls `request_animation_frame` every render reports `idle_frames_per_s` at the display rate.

### `shot`
Writes a 2x PNG (`2W x 2H` px) of the scene. No screen capture (that needs Screen Recording permission): the scene
runs on GPUI's headless test platform (`gpui::HeadlessAppContext`) with the real CoreText text system and the Metal
headless renderer, which draws the window's scene into an offscreen texture and reads it back
(`Window::render_to_image`). Same element tree, layout, fonts and shaders as a window; only presentation differs.

This needs gpui's `test-support` feature, enabled by the spike's default `shot` feature. `test-support` also turns
on GPUI's entity leak detector (a hash-map insert per entity handle); measured overhead on `stress` is within run
to run noise, and `cargo run --release -p spike --no-default-features -- measure ..` measures without it.

## Theme

```rust
use horizon::{ActiveTheme, Theme, ThemeName, ThemeOptions};

Theme::init(ThemeOptions::new(ThemeName::Light), cx); // at launch: resolves every token once
let theme = cx.theme();                                // in render: App / Context<V>
theme.color.fg_muted;                                  // Hsla, token `fg-muted`
theme.depth.elevation[1];                              // Depth recipe for `shadow-hz-1`
theme.text.sm.size; theme.radius.card; theme.space.control_md; theme.font.sans;
Theme::set(ThemeName::Dark, cx);                       // swap + refresh all windows
```

The theme is a GPUI `Global` (see `crates/horizon/src/theme.rs` for why). Tokens are OKLCH strings in
`tokens.rs`, parsed and mixed in OKLCH (`color.rs`, like CSS `color-mix(in oklch, ..)`) and converted to `Hsla` once.
`horizon::surface(depth, radius)` paints a `Depth` recipe (ring, edges, face, drops).

## Adding a scene

1. Create `crates/spike/src/scenes/<name>.rs` (use `_` for `-` in the file name) with

   ```rust
   use gpui::{AnyView, App, AppContext, Window};

   pub fn build(_window: &mut Window, cx: &mut App) -> AnyView {
       cx.new(|_| MyScene::new()).into()
   }
   ```

   where `MyScene: Render`. The window root already paints the canvas colour and sets the sans font, `base` text
   size and `fg` colour.
2. In `crates/spike/src/scenes/mod.rs`, add `mod <name>;` and a `Scene { name, about, build, scroll_at }` entry to
   `SCENES`. `scroll_at` maps the window size to the point `measure` scrolls at: it must be over the scroll container
   (`centre` works for full-window scrollers).
3. Give the scene a scroll container (`div().id(..).overflow_y_scroll()` or `list()`/`uniform_list()`) taller than the
   window, so `measure` has something to scroll.

Scenes: `hello` (Card + Tag smoke test), `stress` (measurement validation), `board`, `long`, `fid-card`, `fid-tag`.
