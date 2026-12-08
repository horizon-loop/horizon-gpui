# horizon-gpui

[HorizonUI](https://horizonui.dev/) in plain Rust on [GPUI](https://crates.io/crates/gpui-pre), with a
kitchensink companion app: a glass (blurred-desktop) window with a sidebar of gallery pages, plus the tooling that
keeps the port honest (frame-time measurement, headless shots, web-vs-native pixel comparison). The siblings are
[horizon-ui](https://github.com/horizon-loop/horizon-ui) (React, the source of truth for tokens and looks) and
[horizon-native](https://github.com/horizon-loop/horizon-native) (Compose Multiplatform for Android, iOS and desktop;
SwiftUI for iOS and macOS).

```
crates/horizon-core/        theme, tokens, OKLCH colour, depth recipes, fonts, icons, Surface, the most reused
                            components, overlay / field / list infrastructure (`infra`)
crates/horizon-<category>/  one crate per component category (actions choice fields data tables feedback overlays
                            navigation text chat agents shell editor), crates/horizon-a2ui/ (A2UI 1.0 renderer) and
                            crates/horizon-openui/ (OpenUI Lang renderer)
crates/horizon/             facade: re-exports every crate and GPUI; `horizon::init`, `horizon::prelude::*`
crates/kitchensink/         the companion app + run / measure / shot / list
samples/hello/              the smallest app, depending on `horizon` the way an app does
fidelity/                   web-vs-native pixel comparison (web stories served from ../horizon-ui)
skills/horizon-gpui/        agent skill (SKILL.md + references/)
```

Pins: `gpui-pre =0.3.7`, `gpui-pre-platform =0.3.7` (`font-kit`, `runtime_shaders`), `gpui-base =0.7.0`. Rust 1.98
(`rust-toolchain.toml`). The code is formatted by hand, not by rustfmt.

## Install

horizon-gpui is not on crates.io. Depend on a release tag:

```toml
[dependencies]
horizon = { git = "https://github.com/horizon-loop/horizon-gpui", tag = "v0.4.8" }
# Optional: draw agent-sent A2UI 1.0 surfaces (MessageProcessor, A2uiSession, A2uiSurface)
horizon-a2ui = { git = "https://github.com/horizon-loop/horizon-gpui", tag = "v0.4.8" }
# Optional: draw model-written OpenUI Lang with HorizonUI's library (OpenUiSession, OpenUiSurface)
horizon-openui = { git = "https://github.com/horizon-loop/horizon-gpui", tag = "v0.4.8" }
```

`horizon` is the only dependency an app needs (`horizon-a2ui` only for A2UI, `horizon-openui` only for OpenUI Lang). `horizon` re-exports the GPUI it is built on as `horizon::gpui` and
`horizon::gpui_platform` (`gpui-pre =0.3.7`, `gpui-pre-platform =0.3.7`); use those paths instead of adding GPUI
yourself, so the build holds one GPUI. If you do add `gpui-pre` directly, pin the same `=0.3.7`.

- **Rust:** 1.98, the toolchain CI and the release check use.
- **Platforms:** macOS (CI builds, lints and tests every commit there, and the release workflow builds an app from
  each tag). Linux and Windows are not supported yet: on Linux the code compiles, but GPUI is built without its
  X11/Wayland backends, so no window opens.

Three steps, from [`samples/hello`](samples/hello/src/main.rs) (`cargo run -p hello` in this repo):

```rust
use horizon::gpui::{App, Entity, QuitMode, Window, WindowOptions, div, prelude::*, px};
use horizon::prelude::*;

fn main() {
    horizon::gpui_platform::application()
        // 1. HorizonUI's icons, served from the binary.
        .with_assets(horizon::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            // 2. Fonts, theme and component setup, once before the first window.
            horizon::init(ThemeOptions::new(ThemeName::Light), cx);
            cx.open_window(WindowOptions::default(), |window, cx| {
                let hello = cx.new(|cx| Hello::new(window, cx));
                // 3. Each window's root: theme fill, base text style, overlays and focus handling.
                horizon::infra::window_root(hello.into(), window, cx)
            })
            .expect("open window");
        });
}
```

Then build views from `horizon::prelude::*`:

```rust
struct Hello {
    name: Entity<TextField>,
}

impl Hello {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Hello { name: cx.new(|cx| TextField::new("name", window, cx).placeholder("my-app")) }
    }
}

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let card = Card::new("project")
            .w(px(400.))
            .title("New project")
            .description("HorizonUI in plain Rust on GPUI.")
            .actions(Badge::new("Rust"))
            .child(FormField::new().label("Name").child(self.name.clone()))
            .footer(
                inline(2)
                    .w_full()
                    .justify_end()
                    .child(Button::new("cancel", "Cancel"))
                    .child(Button::new("create", "Create").variant(ButtonVariant::Primary)),
            );
        div().size_full().flex().items_center().justify_center().child(card)
    }
}
```

`Theme::set(ThemeName::Dark, cx)` switches the theme of every window; the sample does it from a `SegmentedControl`.
`ThemeOptions::new(..).scale(Scale::Small)` (or `Theme::set_scale(Scale::Large, cx)` at runtime) sizes the whole UI
like the web `HorizonProvider` `scale`: small, regular (default) or large.
Releases: [docs/RELEASING.md](docs/RELEASING.md).

## Commands

```sh
cargo check --workspace
cargo run --release -p kitchensink -- list                      # sections, benches, app benches, stories
cargo run --release -p kitchensink -- run [<section|bench|Comp/Story>] [--theme light|dark] [--scale small|regular|large] [--opaque] [--width W --height H]
cargo run --release -p kitchensink -- measure <section|bench|Comp/Story|app-*> [--hover | --click X,Y] [--steps N] [--theme ..] [--opaque]
cargo run --release -p kitchensink -- measure --all [--steps N] [--theme ..]
cargo run --release -p kitchensink -- shot <Comp/Story|section|bench> <out.png> [--theme ..] [--scale ..] [--width W --height H]
fidelity/serve.sh                                               # web story server (FIDELITY_PORT, default 5199)
fidelity/run.sh <slot> <Comp/Story[@width],...> [light|dark|both]
```

Sizes are CSS px (GPUI logical pixels): 1200 x 800 by default, a story's web box size for stories. Theme defaults to
`light`. Every category is a cargo feature of kitchensink (default: all); build one with
`--no-default-features --features <cat>,shot`.

### `run`
Opens the app on the leftmost display (`KS_DISPLAY=right`: the rightmost), without taking focus or activating the app. Sections open in the app shell:
transparent title bar with the traffic lights, a sidebar listing every section by category, the selected section's
page, and Light/Dark and Glass/Opaque switches in the title bar. Glass (default; `--opaque` turns it off) is GPUI's
`WindowBackgroundAppearance::Blurred` (an `NSVisualEffectView` behind a transparent window) with the theme's
translucent `color.window` (root) and `color.chrome` (sidebar, title bar); content surfaces stay opaque. Benches and
stories open in a plain opaque window. Quits when the window closes.

**Glass…** (title bar, feature `glass-panel`, in `all`) opens a popover that tunes the glass live
(`crates/kitchensink/src/glass_panel.rs`):

- theme fills (`GlassTuning`): glass on/off, window alpha, contrast guard (shows the fill alpha it lands on), chrome
  alpha;
- GPUI's AppKit blur view: material (Selection = GPUI's, Sidebar, HeaderView, WindowBackground,
  UnderWindowBackground, HUDWindow, Popover, Menu), blending (behindWindow = GPUI's, withinWindow), desktop tint
  (the `CAChameleonLayer` GPUI hides), saturation (the `colorSaturate` filter GPUI strips), blur radius (the
  backdrop's `gaussianBlur` `inputRadius`, AppKit's is 30). The first change replaces `BlurredView`'s `updateLayer`
  for the process, so the settings survive AppKit's layer updates and glass toggles; the defaults look exactly like
  GPUI's;
- **Reset to defaults**, and **Copy values**, which puts the `ThemeOptions` snippet plus a comment with the blur
  settings on the clipboard.

The blur settings are kitchensink only (the blur view is GPUI's; horizon-core has no AppKit code).

### `measure`
Prints one JSON line on stdout (a human summary goes to stderr):

```json
{"scene":"colors","section":"colors","mode":"scroll","frames":240,"p50_ms":1.91,"p90_ms":3.27,"p99_ms":4.74,"max_ms":5.9,"idle_frames_per_s":0,"idle_after_frames_per_s":0,"blur_view":true}
```

1. Opens the target in a real window on the side display (as `run`), without focus or app activation (so it never steals
   the keyboard from whoever is working), settles 1 s. Frame callbacks of an inactive window still fire at the
   display rate (240 draws for 240 steps). `--focused` activates the app and the window first (takes the keyboard).
2. **Idle:** counts the frames GPUI draws over 2 s with nothing changing: `idle_frames_per_s`. Must be 0 unless an
   animation is visible.
3. **Script**, one input per display frame, dispatched from GPUI's own next-frame callback so each lands just before
   the draw of the same vsync:
   - scroll (default): a precise (trackpad-style) 30 px wheel event, `--steps` times (default 240), 60 steps down and
     60 up, over the target's scroll container (the page for sections);
   - `--hover`: a pointer sweep 15% → 85% → 15% of the height; `frames` counts only the draws hover changes cause;
   - `--click X,Y`: a left click (move, down, up) at that window point every 4th frame, ending after an odd number of
     presses so an overlay its trigger toggles stays open for the idle-after count (`"presses":N` in the JSON);
   - `app-sidebar`: the hover sweep over the sidebar rows; `app-switch`: select the next section every frame (first
     visits build the page); `app-glass`: glass on/off every 8 frames, and after each toggle the AppKit view tree is
     checked for GPUI's blur view and a non-opaque window (`"glass_toggles_verified":"15/15"`).
4. **Samples:** every `Window::draw` of that window during the script, from GPUI's profiler
   (`gpui::profiler::FrameTimingCollector`, `FrameTiming::draw_duration`): the number GPUI's debug frame overlay
   records and GPUIX's `getDebugFrameOverlayStats` reports, with the overlay's nearest-rank percentiles, so results
   compare one to one with the GPUIX baselines (scroll p90 15.1 ms, p99 28-30 ms).
5. **Idle after:** frames over 1 s after the script: `idle_after_frames_per_s` (nothing may keep drawing).

`blur_view` says whether the window had GPUI's blur view when the measurement started (shell windows with glass).
`measure --all` runs every section (scroll and hover), every bench (scroll; `board` also hover) and the app benches,
each in its own process, prints each JSON line as it lands, then a table with a verdict per row (p99 < 8.3 ms, no idle
frames).

Validation: `measure stress` (5,000 unvirtualized rows) reports ~12 ms p50 against ~0.2 ms for `hello`; a scene that
calls `request_animation_frame` every render reports `idle_frames_per_s` at the display rate.

Unfocused vs focused: macOS often runs an inactive background app slowly (same binary, older commits too: `hello` p50
0.45 vs 0.17 ms, `shell-tabs` scroll p99 10.4 vs 2.9 ms), and per process it lands in either mode. Scheduling tier
and a latency-critical `NSProcessInfo` activity change nothing. Sign-off numbers come from `measure --all --focused`
(what someone using the app gets, medians of 3 runs); unfocused runs are fine for A/B on one machine state.

### `shot`
Writes a 2x PNG (`2W x 2H` px) of a story, a section (in the app shell) or a bench. No screen capture (that needs
Screen Recording permission): the target runs on GPUI's headless test platform (`gpui::HeadlessAppContext`) with the
real CoreText text system and the Metal headless renderer, which draws the window's scene into an offscreen texture
and reads it back (`Window::render_to_image`). Same element tree, layout, fonts and shaders as a window; only
presentation differs. A headless window has no desktop behind it, so shots are always opaque.

This needs gpui's `test-support` feature, enabled by kitchensink's default `shot` feature. `test-support` also turns
on GPUI's entity leak detector (a hash-map insert per entity handle); sign-off measurements use a build without it:
`cargo run --release -p kitchensink --no-default-features --features all -- measure ..`.

### Fidelity

```sh
FIDELITY_PORT=5199 fidelity/serve.sh            # once; any free port. Builds fidelity/web/horizon-ui.css if missing.
FIDELITY_PORT=5199 fidelity/run.sh cards Card/Elevations,Tag/Plain
```

`run.sh` shoots the web stories (`fidelity/shoot-web.mjs`, Playwright from the web repo, 2x), shoots the same
stories natively with `kitchensink shot` at the web PNG's CSS size, and compares them (`fidelity/compare.py`: share of
pixels whose max channel difference exceeds 24/255, so hue-only errors count too, plus a web | native | diff sheet
per shot) into `.tmp/fid/<slot>/out`. `fidelity/measure-web.mjs <Comp/Story> <theme> '<selector>'` prints DOM boxes
and computed styles. Around 2-5% is glyph anti-aliasing. Text-dense stories can reach 5-9% without a real
difference: Chrome rounds a font's ascent and descent to whole px and floors the half-leading, GPUI centres the
unrounded metrics, so text lines land up to 1 device px apart (e.g. 12px/16px lines sit lower natively, 13px/18px
higher).

Shot modes come from `fidelity/stories.txt`, so plain story names do the right thing: by default the web shot is the
shrink-wrapped story box; width-filling stories (`PromptComposer/* @640`) render the box as a block that wide;
portalled overlays (`Dialog/* vp=900x660`) shoot the whole viewport, and the native window gets the same size. An
explicit `Comp/Story@<width>` overrides the file. `DarkTheme` stories are dark on either page theme (web and native),
so they are shot once, as `dark`.

## Theme

```rust
use horizon_core::{ActiveTheme, GlassTuning, Theme, ThemeName, ThemeOptions};

horizon_core::infra::init(ThemeOptions::new(ThemeName::Light).glass(true), cx); // at launch: fonts, theme, gpui-base
// .glass_tuning(GlassTuning { window_alpha: 0.8, chrome_alpha: 0.5, contrast_guard: true }) are the defaults
let root = horizon_core::infra::window_root(content, window, cx);             // each window's root view
let theme = cx.theme();                                // in render: App / Context<V>
theme.color.fg_muted;                                  // Hsla, token `fg-muted`
theme.color.window; theme.color.chrome;                // glass-aware window and sidebar fills (`theme.glass_tuning`)
theme.depth.elevation[1];                              // Depth recipe for `shadow-hz-1`
theme.text.sm.size; theme.radius.card; theme.space.control_md; theme.font.sans;
Theme::set(ThemeName::Dark, cx);                       // swap + refresh all windows
Theme::set_glass(false, cx);                           // + window.set_background_appearance(Opaque)
Theme::set_glass_tuning(GlassTuning { window_alpha: 0.7, ..GlassTuning::default() }, cx); // glass fill coverage
```

The theme is a GPUI `Global` (see `crates/horizon-core/src/theme.rs` for why). Tokens are OKLCH strings in
`tokens.rs`, parsed and mixed in OKLCH (`color.rs`, like CSS `color-mix(in oklch, ..)`) and converted to `Hsla` once.
`horizon_core::surface(depth, radius)` paints a `Depth` recipe (ring, edges, face, drops).

## Adding gallery pages, stories and benches

- **Sections and stories** of a category go in `crates/kitchensink/src/{sections,stories}/<cat>/mod.rs`:
  `pub const SECTIONS: &[Section]` / `pub const STORIES: &[Story]`. API and rules:
  `skills/horizon-gpui/references/kitchensink.md`.
- **Benches** (fixed perf workloads, plain window): `crates/kitchensink/src/benches/<name>.rs` exposing
  `pub fn build(&mut Window, &mut App) -> AnyView`, registered in `BENCHES` in `benches/mod.rs` with `scroll_at`, the
  point `measure` scrolls at (over the scroll container; `centre` for full-window scrollers). Benches: `hello`
  (Card + Tag smoke test), `stress` (measurement validation), `board` (`KS_BOARD=columns|flat|scroll|cards`), `long`
  (`KS_LONG=rows|blocks|scroll`; `KS_CARDS=horizon|plain` for both).

## Licence

Apache License 2.0, copyright 2026 HorizonLoop SRL. See `LICENSE` and `NOTICE`. The vendored agent skills in
`skills/gpui-kit*` are Longbridge's, also Apache-2.0 (`skills/README.md`).
