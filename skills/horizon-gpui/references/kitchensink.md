# Kitchensink: gallery sections, fidelity stories, tooling

`crates/kitchensink` is the HorizonUI companion app (a glass window with a sidebar of gallery pages) and the check-loop
tool (`run`, `measure`, `shot`, `list`). Every category crate shows its components in **sections** and ports the web
preview stories as **stories**. Source: `crates/kitchensink/src/registry.rs` (types), `app.rs` (shell),
`measure.rs`, `shot.rs`, `benches/` (fixed perf workloads), `sections/foundations.rs` (an example section).

## Where your code goes

| Path | Owner | Holds |
| --- | --- | --- |
| `src/sections/<cat>/mod.rs` (+ files beside it) | the `<cat>` slice | `pub const SECTIONS: &[Section]` |
| `src/stories/<cat>/mod.rs` (+ files beside it) | the `<cat>` slice | `pub const STORIES: &[Story]` |

`<cat>` is a cargo feature of kitchensink that enables the optional `horizon-<cat>` dependency (`basics` and `infra`
are `horizon-core`, no extra crate). Default features = every category + `shot`. The registries
(`sections/mod.rs`, `stories/mod.rs`) already list every category; you only fill your own dir. Import components
from your crate (`use horizon_<cat>::prelude::*;`) and core (`use horizon_core::prelude::*;`).

## Sections (gallery pages)

```rust
use crate::registry::{Page, Section};
use gpui::{App, AppContext, ParentElement, Styled, Window, div, px};
use horizon_core::prelude::*;

pub const SECTIONS: &[Section] = &[
    Section { id: "buttons", title: "Buttons", build: buttons },
];

fn buttons(page: &mut Page, _window: &mut Window, cx: &mut App) {
    page.note("Every variant at every size.");
    page.heading("Variants", Some("Primary, secondary, ghost."));
    page.demo("Primary", |_, _| Button::new("primary", "Save").variant(ButtonVariant::Primary));
    page.row(|_, cx| div().flex().gap(px(8.)).child(/* .. */));
    // Stateful demo: create the entity ONCE here, capture the handle.
    let field = cx.new(|cx| TextField::new("email", cx));
    page.demo("Text field", move |_, _| field.clone());
}
```

- `Section { id, title, build }`: `id` is the CLI name (`kitchensink run buttons`) and must be unique across the
  gallery (kebab-case; `colors`, `type`, `depth`, `sizes` belong to the app's Foundations). `title` is the sidebar
  label and page title. The sidebar groups sections under the category title.
- `build(page, window, cx)` runs once, the first time the page opens in a window. It adds rows:
  `page.heading(title, Some(desc))`, `page.note(text)`, `page.demo(label, render)` (small label above the content),
  `page.row(render)` (bare). `render: Fn(&mut Window, &mut App) -> impl IntoElement + 'static` runs every frame the
  row is visible; read the theme inside it (`cx.theme()`), so theme switches just work.
- Performance is the default, if you keep to it: the page is **one `list()`** (only rows near the viewport are
  built) inside its own **cached view**, so scrolling or hovering re-renders only that page's visible rows; the
  sidebar and title bar are separate cached views.
  - Keep each row short (no taller than about one card). A tall demo is several rows.
  - Hover/press via element styles (`.hover()`, `.active()`) on elements with an `.id(..)`.
  - Create entities in `build`, never inside a row closure (a closure runs every frame).
  - Anything animated: its own small entity embedded with `.cached(..)` at a fixed size (see the skill's perf rules).
- Ids inside rows: domain ids (`("variant", "primary")`), never list indexes.

## Stories (fidelity)

A story is one web preview story (`horizon-ui/.design-sync/previews/<Comp>.tsx`, export `<Story>`),
ported with the same content and size.

```rust
use crate::registry::{Story, element_fn};

pub const STORIES: &[Story] = &[Story {
    component: "Tag",          // web file name
    story: "Plain",            // web export name
    width: 322., height: 54.,  // the web story box in CSS px (web PNG / 2)
    build: |_window, _cx| element_fn(|_, _| div().flex().gap(px(8.)).p(px(16.)).children(["infra"].map(Tag::new))),
}];
```

- `build` runs once per window and returns the render closure (`element_fn(..)`), so stateful stories create their
  entities in `build` and capture them. The story renders top-left in a `width` x `height` window on the theme canvas
  with the base text style (sans, `base`, `fg`), like the web `#story` box.
- CLI name `<Comp>/<Story>`; fidelity file name `<Comp>--<Story>--<theme>.png`.
- Width-filling stories (`w-full`, `flex-1`) and portalled overlays (dialogs, sheets, popovers, menus, tooltips) need
  a web shot mode: add a line to `fidelity/stories.txt` (`PromptComposer/* @640`: the web box is a block that wide;
  `Dialog/* vp=900x660`: the whole viewport, native window the same size). `@<w>` on a `run.sh` item overrides it.
- `DarkTheme` stories are dark whatever `--theme` says (the web wraps them in a dark provider); `run.sh` shoots them
  once, as `dark`.
- Example: `src/stories/basics/card.rs`.

## Commands

```sh
export CARGO_TARGET_DIR=/tmp/hz-target/<YourAgentName>
KS="cargo run --release -p kitchensink --no-default-features --features <cat>,shot --"   # only your category
$KS list                                              # sections, benches, app-shell benches, stories
$KS run [<section|bench|Comp/Story>] [--theme light|dark] [--scale small|regular|large] [--opaque] [--panel-glass] [--width W --height H]
$KS measure <section|bench|Comp/Story|app-*> [--hover | --click X,Y [--type TEXT] | --drag X,Y,DX,DY] [--steps N] [--theme ..] [--opaque] [--panel-glass] [--width W --height H]
$KS measure --all [--steps N] [--theme ..]            # every section (scroll + hover), bench and app benchmark
$KS shot <Comp/Story|section|bench> <out.png> [--theme ..] [--scale ..] [--panel-glass] [--width W --height H]   # 2x PNG, headless
FIDELITY_PORT=5199 fidelity/run.sh <slot> <Comp/Story[@w],...> [light|dark|both]
```

- `run`: the app on the leftmost display (`KS_DISPLAY=right`: rightmost) without focus (sections open in the shell; benches and stories in a plain
  window). Glass on unless `--opaque`. Close it when done. The title bar's **Glass…** button (feature `glass-panel`,
  in `all`; `src/glass_panel.rs`) opens a popover that tunes the glass live: `GlassTuning` (window alpha, contrast
  guard, chrome alpha, glass on/off; panel glass on/off with the alphas in force, panel alpha) and GPUI's AppKit blur
  view (material, blending, desktop tint, saturation, blur radius), with Reset to defaults and Copy values (the
  `ThemeOptions` snippet + the blur settings as a comment).
  The blur settings replace `BlurredView`'s `updateLayer` once changed, so they survive AppKit layer updates and
  glass toggles. Drag cost: an alpha slider re-themes, which refreshes every window (the page under the panel sets
  the cost); the radius slider only redraws the slider. Never build drags on GPUI's `on_drag`: it refreshes the
  whole window on every move while a drag is active (`Slider` and `SplitPane` use window-level mouse listeners).
- `--panel-glass` turns on `ThemeOptions::panel_glass` (translucent floating panels) in every window, headless shots
  included: a panel shows the app under it, so unlike window glass it needs no desktop. The native-only stories
  `Glass/Menu`, `Glass/Popover` (plus a tooltip bubble), `Glass/Dialog` and `Glass/Palette` (feature `overlays`) put
  open panels over dense content; shoot each with and without the flag.
- `measure` prints one JSON line (human summary on stderr):
  `{"scene":"buttons","section":"buttons","mode":"scroll","frames":240,"p50_ms":..,"p90_ms":..,"p99_ms":..,
  "max_ms":..,"idle_frames_per_s":0,"idle_after_frames_per_s":0,"blur_view":true}`. Pass: `p99_ms` < 8.3 (aim < 5;
  hover < 4), both idle counts 0 unless an animation is visible. `--hover` sweeps the pointer over the page instead of
  scrolling; `frames` then counts only the draws hover changes cause (0 = nothing hoverable under the path).
  Sign-off: `measure --all --focused` (activates the window; ask first, it takes the keyboard). Unfocused runs land
  at random in a ~2.5-3.5x slower mode on macOS (inactive app), so compare medians of 3+ runs in one mode only.
  `--click X,Y` (window CSS px) clicks there (move, left down, up) every 4th frame and ends after an odd number of
  presses, so an overlay its trigger toggles is open during the idle-after count; JSON adds `"presses":N`. Use it for
  "opening a menu / popover / dialog: no frame over 8.3 ms, idle 0 with it open". `--click X,Y --type TEXT`
  (mode `"type"`): one press at X,Y, 4 frames for what it opened to settle, then one keystroke per frame
  (`Window::dispatch_keystroke`: key down, then the focused input's text input; shift for capitals, `space` for
  blanks) for each character of TEXT, then one backspace per frame until it is all gone (`--steps` ignored); the
  overlay stays open for the idle-after count; JSON adds `"presses":1,"keys":N` (N = 2 × chars). Use it for "typing
  in a palette / combobox filter: every keystroke's frame under 8.3 ms, idle 0 after". `frames` near `keys` means
  the keys landed; `frames` 1 means nothing focused took them (wrong point). `--drag X,Y,DX,DY` (mode `"drag"`):
  move to X,Y and press the left button, then one move per frame with the button held, (DX,DY)/60 per step out to
  X+DX,Y+DY and back (60-step legs like the scroll script, `--steps` moves in all, default 240 = two round trips),
  then release where the pointer is. Use it for splitters, sliders, reorder drags: every move's frame under 8.3 ms,
  idle 0 after the release. E.g. `SplitPane/Horizontal --drag 167,96,80,0 --steps 120` draws 122 frames (one per
  move); `frames` ≈ 2 means the press missed the drag handle. Shell geometry for coordinates:
  sidebar 240 px wide, title bar 44 px tall, page rows start at x = 272; or read them off a `shot` (2x PNG, px / 2).
  Sections are measured in the shell (glass), so the numbers include the shell.
- `shot` of a section renders the whole shell (opaque: a headless window has no desktop to blur).
- Measuring needs a build without gpui's leak detector for sign-off numbers:
  `--no-default-features --features <cat>` (no `shot`). Others' agents load the CPU; numbers are indicative.

## Fidelity

1. Web server (once, foreground or as a background service): `FIDELITY_PORT=5199 fidelity/serve.sh`. It builds
   `fidelity/web/horizon-ui.css` from the web repo if missing and serves `?c=<Comp>&s=<Story>&theme=..`. Use another
   port if 5199 is taken (`FIDELITY_PORT=5299 fidelity/serve.sh`, then `FIDELITY_PORT=5299 fidelity/run.sh ..`).
2. `fidelity/run.sh <slot> Comp/Story,..`: web shots (Playwright from the web repo, 2x), native shots at the web
   PNG's CSS size, `compare.py` → scores (% pixels with channel diff > 24) and `web | native | diff` sheets in
   `.tmp/fid/<slot>/out/`. Set `KS_FEATURES=<cat>` to build only your category. Look at the sheets.
3. `node fidelity/measure-web.mjs <Comp/Story> <theme> '<css selector>'` prints DOM boxes and computed styles for
   pinning a deviation.

Target <= 5% (2-5% is glyph anti-aliasing); explain anything above concretely.
