---
name: horizon-gpui
description: 'HorizonUI in plain Rust GPUI, in the horizon-gpui repo (crates/horizon-core, crates/horizon-<category>, crates/horizon facade, crates/kitchensink app). Use when writing or changing a HorizonUI component (Button, Card, Tag, Surface, Text, Icon, fields, overlays, tokens, depth recipes), its padding, spacing, gaps or corner radii, a kitchensink section, story or bench in Rust/GPUI; when porting a HorizonUI look from the web or GPUIX version; when a GPUI view scrolls or animates slowly or redraws while idle; and before calling GPUI UI work done (check loop: cargo check, padding audits and spacing lint, kitchensink run/measure/shot, fidelity/run.sh). Complements the gpui-kit skill, which holds the general GPUI references.'
---

# HorizonUI on GPUI

Repo root: `horizon-gpui`. Paths below starting with `../` are siblings of the repo (e.g. `../horizon-ui`, the web HorizonUI repo).
`crates/horizon-core` holds tokens, color math, depth recipes, the surface, the most reused components and the
overlay / field / list infrastructure; `crates/horizon-<category>` one crate per component category;
`crates/horizon` re-exports all of them; `crates/kitchensink` is the gallery app plus the run/measure/shot tooling.
References: [components.md](references/components.md) (stateless component pattern),
[infra.md](references/infra.md) (stateful component and overlay patterns),
[kitchensink.md](references/kitchensink.md) (gallery sections, fidelity stories, commands),
[padding.md](references/padding.md) (**strict padding rules P1–P11 and their checks: read before any layout work**).

General GPUI mechanics live in the `gpui-kit` skill: [entities](../gpui-kit/references/gpui/entity.md),
[elements](../gpui-kit/references/gpui/element.md), [ElementId](../gpui-kit/references/gpui/element-id.md),
[layout and style](../gpui-kit/references/gpui/layout-style.md), [Coding Guides](../gpui-kit/references/coding-guides.md).
Read those for API shape. This skill covers what is specific to HorizonUI, performance, and the check loop.

gpui-kit writes `use gpui_kit::*` and `gpui_kit::base`. This repo depends on the crates directly: `gpui`
(package `gpui-pre` 0.3.7), `gpui_platform`, `gpui_base` (0.7.0). Never use gpui-kit's styled components
(`gpui_kit::component`, gpui-component): HorizonUI is our own look. `gpui_base` behavior (text input, overlays,
focus traps, virtual lists, `h_flex`/`v_flex`) is fine. The design-guides skill is generic advice; where it conflicts
with the HorizonUI look, the HorizonUI look wins.

## Ground truth and sources

- **Looks:** web HorizonUI is the source of truth: `../horizon-ui/src/components/**`,
  `src/styles/*.css`, `src/theme/tokens.ts`. HorizonUI 1.1 (soft depth, below) is in both: web `docs/decisions.md`
  decision 9, design `docs/design/horizon-1-1.bluedoc.json` here. The web draws sunken looks with one inset shadow
  where GPUI has a top edge plus an inner shade, so wells and pressed keys can differ by a few levels in fidelity runs.
- **CSS → GPUI translation:** the GPUIX port already solved each effect with GPUI primitives. Read it before
  inventing a recipe:
  - `horizon-ui-gpuix/src/theme/depth.ts`: every tactile look (key, keyDown, tray, well, ink, accent, danger, ai,
    elevation 0–4) as ring / edge colours / face / inset / drops. Lines 1–11 explain the layering; the
    `shadow-hz-1..4` numbers are `LEVELS` (143–158).
  - `horizon-ui-gpuix/src/components/foundations/Surface.tsx`: how one `Depth` is painted as stacked layers.
  - `horizon-ui-gpuix/src/components/foundations/Text.tsx`, `Icon.tsx`: text runs, mono caps, icons.
  - `horizon-ui-gpuix/PORTING.md`: facts that bite (28–78) and the building-block table (79–100).

Mapping rules that transfer to Rust:

- **Ring outside the box.** CSS `box-shadow: 0 0 0 1px` takes no layout. A GPUI border does take layout
  (it goes to Taffy, gpui `src/taffy.rs:495`) and would grow every control by 2px. Surface paints the ring as an
  absolute layer 1px outside with radius + 1 (`Surface.tsx:80-82, 128-130`).
- **Layered depth.** Outer element: edge gradient (lit top edge → bottom edge) as background plus the wide drop.
  Face: absolute, inset 1px top and bottom, so the edges show as 1px bands (`depth.ts:7-11`,
  `Surface.tsx:97`). Dark elevations get a lit top edge `mix(face, WHITE, hi)` (`depth.ts:170`). Tight + wide
  drop: CSS stacks both; Surface paints the tight drop on a full-size opaque copy of the outer paint
  (`depth.ts:37-39`, `Surface.tsx:104-108`). Native GPUI takes a `Vec<BoxShadow>` (`.shadow(vec![..])`), so one
  element can carry both drops; but drop shadows are not clipped to outside the box (Metal shader only clips
  inset shadows, `gpui-pre-apple/src/shaders.metal:545-551`), so the face over them must be opaque.
- **Inset wells.** Sunken looks (well, keyDown) start the face gradient at a shade and reach the fill after
  `inset.size` px (3 light, 4 dark): `depth.ts:9, 33-34, 105, 119`, `Surface.tsx:92-96`. GPUI 0.3.7 also has inset
  shadows (`BoxShadow::inset()`, gpui `src/style.rs:358, 389`), painted after the background
  (`style.rs:740`). Either works; match the web pixels.
- **Gradients have two stops** (gpui `src/color.rs:784`). Three-stop AI gradient = two halves split at 0.55
  (`depth.ts:24-26, 129-133`, `Surface.tsx:44-50`).
- **Disabled fade: one quad.** GPUI has no group opacity: `.opacity()` multiplies into each primitive
  (`window.rs:4030-4045`, applied per primitive at `window.rs:4386` etc.), so stacked layers each fade and the
  face shows through. Faded, Surface paints the face full-bleed with no edges, drops or tight layer
  (`Surface.tsx:84-87, 97, 106, 119-120`).
- **Focus ring:** 2px, offset 1px outside the edge (absolute, inset −3, radius + 3): `Surface.tsx:132-144`.
- **Mono caps tracking:** GPUI has no letter-spacing (no `letter_spacing` anywhere in gpui-pre 0.3.7 `src/`).
  Tracked caps place each glyph in a fixed cell of `(0.6 + tracking)em` (`Text.tsx:15-17, 25-27, 35-61`).
  Opt-in only, for labels that appear once; never in table or list rows (one element per glyph).
- **Icons:** lucide ships `stroke-width="2"`; HorizonUI draws 1.6 (`Icon.tsx:9, 20, 24`). Icons take no
  hitbox (`Icon.tsx:19, 25`).
- **Hairlines** (`hz-hairline-*`, inset shadows in CSS) are absolute 1px lines that take no layout, not borders:
  in `horizon-ui-gpuix/src/components/`: `overlays/Dialog.tsx:174-175`, `overlays/Accordion.tsx:111-114`,
  `overlays/Sidebar.tsx:331-332`.
- **Clipping is rectangular.** `overflow_hidden` clips to the rect, not the radius (`PORTING.md:31`; gpui
  `ContentMask` is bounds only, `window.rs:2127-2130`). A differently coloured child of a rounded box rounds its own
  corners.
- **Hover never moves anything:** keycap hover is an overlay tint; press sinks 1px (`PORTING.md:23-24`).

GPUIX limits that native GPUI does not have: dashed borders exist (`.border_dashed()`, gpui `src/styled.rs:500`);
italic exists (`styled.rs:594`); multiple and inset shadows exist (above).

## HorizonUI 1.1: soft depth

The look is soft skeuomorphism: lit top edges, gentle gradients, hairline rings and soft drops, **spent once or twice
per bar**. Rules:

- **Trays float.** A tray is only for a bar floating over content (canvas toolbar, action bar, selection toolbar).
  Keys docked in chrome (title bar, panel headers, status bar) sit bare on the chrome as ghosts, no tray. A floating
  tray keeps P11's distance from every edge and rounded corner of the surface under it.
- **Depth budget:** a tray (toolbar, action bar, selection toolbar) is the raised thing. Inside it, at
  most one raised element (the selected key, a select trigger) and one sunken element (a search well, a held toggle).
  Everything else is a ghost: no surface at rest, hover and press tint in place. `Toolbar` makes its keys round
  `KeyLook::Ghost` keys; a toggled-on ghost key is raised with the `key` recipe, the SegmentedControl thumb's look.
- **Never nest depth inside depth:** no sunken badge inside a raised button, no keycap inside a card.
- **Selection is raised, not sunken.** Selected keys, segmented thumbs and highlighted rows, tabs and options all use
  the raised `key` recipe (`depth.highlight` for rows). `key_down` is only for presses of standalone keycaps and
  secondary buttons.
- **Radius:** tiers 6 / 8 / 12 / 16 plus pills (`tokens.rs` `RADIUS`). Toolbars are pills of round keys
  (`TrayRadius::Full`); square keys (8) sit in trays of 16 with padding 8.
- **Separators:** one line (`depth.groove`), 18px tall in a 40px key row; no engraved highlight line.
- **Fills:** ink, accent and danger keep half of 1.0's gradient and lit edge; the AI fill has no glow.

## Padding (strict)

Read [references/padding.md](references/padding.md) before writing or changing any layout. The short form:
scale 0 2 4 6 8 10 12 16 20 24 32 40 48 (off-scale needs `// optical:` or `// web:`); containers of controls pad all
sides equally; `inner radius = outer radius − padding`; padding ≥ the gap between children; one-line content is
centred by height, not padding; text keeps ≥ 8px from any filled edge (cards 16, panels 20). State the numbers
(padding, gap, height, radius, child radius, the radius arithmetic) before writing the container, and add a padding
audit test (`horizon_core::audit`) for every new container component.

## Performance rules

Budget: p99 frame < 8.3 ms (120 Hz ProMotion). Baseline to beat (GPUIX "AI agents" page scroll): p99 28–30 ms.

How GPUI invalidates (gpui-pre 0.3.7 source, `src/`):

- `cx.notify()` marks the view dirty and every ancestor view dirty (`window.rs:2148-2160`). A dirty view re-runs
  `render`, layout and paint for its whole subtree.
- A child entity added with `.child(entity)` is **not** cached: it re-renders whenever its parent does
  (`view.rs:423-443`).
- `entity.cached(style)` reuses the previous frame's prepaint and paint when the view is clean **and** its bounds,
  content mask and text style are unchanged **and** no enclosing cached view is re-rendering
  (`view.rs:484-511, 563-568`: re-rendering sets `window.refreshing`, which forces nested caches to refresh). The
  style must give a definite size; the cached view is not measured from its content (`view.rs:233-243`).
  Consequence: a cached view whose origin moves (inside a scrolled region) re-renders each scrolled frame.
- `window.request_animation_frame()` notifies the current view on the next frame (`window.rs:2622-2625`).
  `with_animation` requests frames only until the animation is done; `.repeat()` requests forever
  (`elements/animation.rs:348-350, 468`). Under `reduce_motion` no frames are requested (`animation.rs:77-81`).
- A `.hover()` style change notifies the view that owns the element (`elements/div.rs:2850-2861`).

Rules:

1. **Split into entities by update frequency** and wrap stable regions in `.cached(...)` under an uncached parent.
   Zeron: the sidebar is its own `SidebarPane` entity so transcript and caret frames reuse its scene
   (`/tmp/zeron/crates/ui/src/shell.rs:1777-1796`), embedded with
   `self.sidebar_pane.clone().cached(StyleRefinement::default().w(..).h_full().flex_none())` (`shell.rs:6863-6871`).
   Zeron's transcript scene reuse on unrelated frames: `/tmp/zeron/docs/performance-macos.md:20-23`.
2. **Isolate anything that animates** in a tiny cached entity so its frames do not re-render siblings. Zeron
   `MiniSpinner` keeps a `MiniSpinnerView` entity in element state and embeds it with a fixed-size `.cached(...)`
   (`/tmp/zeron/crates/ui/src/loaders.rs:197-224`).
3. **Long content goes in `list()` / `uniform_list()`**, which build only rows near the viewport. Zeron transcript:
   `list(self.list.clone(), cx.processor(Self::render_row))` (`transcript.rs:9229-9231`); stable row ids
   `{msgId}#{partId}.{blockIx}` and rows cached by content fingerprint (`transcript.rs:4-15`); row-set changes
   become one minimal `ListState::splice` from an (id, version) diff (`transcript.rs:1927-1929, 5022`); in-place
   changes use `remeasure_items` to keep measured heights as hints and hold the scroll anchor
   (`transcript.rs:5010-5020`). API: gpui `elements/list.rs:314` (`ListState::new`), `:412`, `:503`;
   `uniform_list` needs an id and equal row heights (`elements/uniform_list.rs:18-27`).
4. **Hover and press state stay in the row.** Hover state on the list re-renders every row whenever a row slides
   under the pointer, which is every wheel event while scrolling (`horizon-ui-gpuix/PORTING.md:58-59`, GPUIX
   `HoverRow` in `data/DataGrid.tsx:391`). In GPUI prefer element styles (`.hover()`, `.active()`) over view
   fields; they still notify the owning view, so keep that view small.
5. **No frames while idle.** Request frames only while something animates; stop when done. Never notify
   unconditionally from `render` (gpui-kit `coding-guides.md:235-237`). Zeron additionally parks its macOS
   display link when frame requests stop (`/tmp/zeron/docs/performance-idle-presence.md:70-73`, fork
   `https://github.com/zeronsh/zui`); we use stock gpui-pre, so measure `idle_frames_per_s` instead of assuming.
   Known trap: gpui-base's `Scrollbar` holds visibility for `ScrollbarMotion::idle` (default 2 s) after each scroll
   or bar hover and then notifies its view once (`gpui-base scrollbar.rs`, `idle_timer_scheduled`). HorizonUI
   bars are `Always` and fade themselves, so `infra::init` sets the hold to 0; keep it that way.
6. **Element count is cost.** Measured on GPUIX per scrolled frame: ~11 µs per div or svg, ~32 µs per text run,
   ~43 µs per Surface (`PORTING.md:53-54`). Rough guidance only for native GPUI; measure. Draw repeated decoration
   (dashes, dots, ticks) as one svg or path, not one div each (`PORTING.md:52-53`).
7. **Deep stretch columns are slow in Taffy:** nested column flex boxes with default stretch and no definite
   width roughly double layout time per level in GPUIX (`PORTING.md:49-51`). Give inner columns a width or a
   non-stretch alignment.
8. **Fonts: never shape with the variable Inter.** With the installed `Inter-VariableFont_opsz,wght.ttf`, CoreText
   asks `fontd` over XPC each time a line is shaped (~30% of draw time; spike `long` scroll p99 12-14 ms vs 4.6 ms).
   `horizon_core::fonts` bundles static Inter (400-700, italic 400-600) and JetBrains Mono (400/500, italic 400) and
   `Theme::init` registers them (memory fonts win). GPUI does not synthesize italics or weights: a style or weight
   that is not bundled renders with the nearest bundled face, so bundle the face before using it.
9. **Keep list rows short.** GPUI keeps only the previous frame's line layouts, so a row scrolling back into view
   is shaped again in full; each spike scales with row height. Spike `long`: blocks as rows p99 8-9 ms, rows no
   taller than one card p99 4-6 ms (a tall card can be drawn as clipped slices across rows).
10. **Scope hover to a small cached view.** Spike `board`: one cached entity per column (each a `list()`), hover
    p99 2.1 ms; one view owning all four columns re-renders all of them on every hover (~2x cost). An entity per
    card is not worth it (hover p50 1.0 ms, no scroll gain, needs height measuring).

## The check loop

Run all of it before calling UI work done. Compiling is not done. Full reference, including how to add sections and
stories: [references/kitchensink.md](references/kitchensink.md).

```sh
export CARGO_TARGET_DIR=/tmp/hz-target/<YourAgentName>   # never the repo's target/
cargo check -p horizon-<cat>                              # or --workspace when you own shared code
cargo test -p horizon-<cat>                               # behaviour tests (crates/horizon-<cat>/tests/), padding audits included
cargo test -p horizon-core --test spacing_scale           # padding rule P1: spacing literals on the scale
KS="cargo run --release -p kitchensink --no-default-features --features <cat>,shot --"   # or plain `-p kitchensink --`
$KS list                                                  # sections, benches, app benches, stories
$KS run <section> [--theme light|dark] [--opaque]         # look at it (glass app, leftmost display or KS_DISPLAY=right, no focus)
$KS measure <section|bench> [--hover | --click X,Y] [--steps N] [--theme ..]   # scroll / hover sweep / clicks
$KS measure --all                                         # every section, bench and app benchmark: JSON lines + table
$KS shot <Comp/Story|section|bench> <out.png> [--theme ..] [--scale small|regular|large] [--width W --height H]   # 2x PNG, headless
FIDELITY_PORT=5199 fidelity/run.sh <slot> <Comp/Story[@w],...>   # web vs native scores + sheets in .tmp/fid/<slot>/out
```

Windows default to 1200×800 CSS px, stories to their web box (`crates/kitchensink/src/main.rs:94`). `--steps`
defaults to 240 wheel events of 30 px, one per display frame, 60 down then 60 up (`measure.rs:37-41`). Sections
are measured inside the app shell (glass unless `--opaque`); benches and stories in a plain window. `shot` renders
headless through GPUI's test platform and Metal (feature `shot`, pulls gpui `test-support`, which adds a leak
detector, `crates/kitchensink/Cargo.toml:49`); sign-off numbers come from a build without it:
`--no-default-features --features <cat>` (or `all`). Headless shots have no desktop behind them, so they are
always opaque; glass is checked by `measure app-glass` (AppKit blur view present after each toggle).

Benches (`crates/kitchensink/src/benches/`, ported from the spike): `hello`, `stress` (5,000 unvirtualized rows,
validates `measure`), `board` (`KS_BOARD=columns|flat|scroll|cards`), `long` (`KS_LONG=rows|blocks|scroll`;
`KS_CARDS=horizon|plain` for both). App benches: `app-sidebar` (hover sweep over the sidebar), `app-switch` (one
section switch per frame), `app-glass` (glass toggles). `measure` prints one JSON line:
`{"scene":..,"section":..,"mode":"scroll|hover|switch|glass","frames":N,"p50_ms":..,"p90_ms":..,"p99_ms":..,
"max_ms":..,"idle_frames_per_s":..,"idle_after_frames_per_s":..,"blur_view":..}`.

Theme in components: `horizon_core::infra::init(ThemeOptions::new(ThemeName::Light).glass(true), cx)` once (fonts,
theme, gpui-base, overlay host) and `horizon_core::infra::window_root(content, window, cx)` as each window's root;
read with `use horizon_core::ActiveTheme; cx.theme()` (`crates/horizon-core/src/theme.rs:212, 262`):
`.color.<token>` (Hsla), `.color.window` / `.color.chrome` (glass-aware window and sidebar fills),
`.depth.elevation[0..=4]`, `.depth.elevation_on(level, fill)` (`depth.rs:335`), `.radius.card`, `.text.sm`, `.space`,
`.inset.tray_pad`, `.font.sans`. UI size: `ThemeOptions::scale(Scale::Small | Regular | Large)` / `Theme::set_scale`
picks the height, radius, text and tray tables; spacing literals go through `sp(n)` (references/padding.md P1). `Theme::set(name, cx)`, `Theme::set_glass(bool, cx)`, `Theme::set_glass_tuning(GlassTuning, cx)` (glass
fill alphas, contrast guard) swap and refresh every window (glass also needs
`window.set_background_appearance(..)`, see `crates/kitchensink/src/app.rs`). One Surface element carries the whole
CSS shadow stack: the ring is a 1px spread shadow, lit/bottom edges are inset shadows (`Depth::box_shadows()`,
`depth.rs:98`), so no extra layers. Exception: a translucent face (the dark keycap, fg tints at 11% / 8% that
composite over any surface) would show the drop and ring through it, so Surface paints those as layers outside the box
(`Depth::translucent`, `surface.rs` `outer_layers`).

Floating panels (menus, select / combobox lists, popovers, hover cards, tooltips, the modal command palette, dialogs
and sheets, the model picker) take their look from `theme.panels` (`tray`, `overlay`, `tooltip`, `dialog`,
`dialog_footer`), never `depth.tray` / `depth.elevation[3..4]` directly, and paint it with `Surface::on(..).panel(true)`.
Solid by default (the same recipes); `ThemeOptions::panel_glass(true)` / `Theme::set_panel_glass` make the faces
translucent at `GlassTuning::panel_alpha` (contrast-guarded) and `panel(true)` then clips their drops around all four
sides beside the base. No backdrop blur in GPUI 0.3.7: a glass panel tints what is under it (`docs/glass.md` has the
path to real blur). `ThemeOptions::reduced_transparency` (ORed with the macOS setting by `Theme::init`) turns window and
panel glass solid. A new floating panel copies this; a new tray inside the page keeps `depth.tray`.

Fidelity against the web: start the web server once (`FIDELITY_PORT=5199 fidelity/serve.sh`, any free port), then
`fidelity/run.sh <slot> <Comp/Story,...>` shoots the web stories (Playwright, 2x), shoots the native stories with
`kitchensink shot` at the web PNG's size, and runs `fidelity/compare.py`. `compare.py` pairs files by name, crops the
native image to the web size from the top-left, and scores the share of pixels whose channel difference exceeds
24/255. Open the web | native | diff sheet in `.tmp/fid/<slot>/out/`; do not trust the number alone.

Pass thresholds:

| Check | Pass |
| --- | --- |
| `cargo check` | no errors, no new warnings |
| `spacing_scale` and padding audit tests | pass; a new container component adds its audit (`references/padding.md`) |
| fidelity score | ≤ ~5% (2–5% is glyph anti-aliasing, `horizon-ui-gpuix/PORTING.md:134`); anything above is a real deviation |
| `measure` `p99_ms` | scroll < 8.3 (aim < 5), hover < 4 |
| `measure` `idle_frames_per_s`, `idle_after_frames_per_s` | 0 (no running animation in view) |

## Where to look things up

Grep the pinned source before guessing an API. The compiler is the fast oracle: `cargo check` after each small
step beats reasoning about signatures.

- GPUI: `~/.cargo/registry/src/*/gpui-pre-0.3.7/src/` and `examples/` (`hello_world.rs`, `uniform_list.rs`,
  `list_example.rs`, `animation.rs`, `opacity.rs`, `shadow.rs`, `scrollable.rs`, `input.rs`, `focus_visible.rs`).
  Metal shaders: `gpui-pre-apple-0.3.7/src/shaders.metal`. Style macros (`.shadow`, sizes):
  `gpui-pre-macros-0.3.7/src/styles.rs`.
- gpui-base: `~/.cargo/registry/src/*/gpui-base-0.7.0/src/` (`lib.rs` re-exports; `virtual_list.rs`, `input/`,
  `focus_trap.rs`, `popover.rs`, `styled.rs`).
- gpui-kit skill references (above) for patterns; `references/gpui/*-best-practices.md` for pitfalls.
- Zeron (production pure-GPUI app, MIT): `/tmp/zeron/crates/ui/src` (`shell.rs`, `transcript.rs`, `loaders.rs`),
  `/tmp/zeron/docs/performance-*.md`, `docs/research/gpui.md` (list/animation API notes).
- HorizonUI look: the web and GPUIX files in "Ground truth".

## Common GPUI mistakes (verified in gpui-pre 0.3.7)

- **No `.id()`, no interactivity.** `.on_click`, `.active`, `.overflow_*_scroll`, `.track_scroll` live on
  `StatefulInteractiveElement` (`elements/div.rs:1300+`), reached via `.id(..)` → `Stateful<Div>` (`div.rs:779`).
  `.hover()` compiles without an id, but the repaint on hover change is wired through element state, which only
  exists with an id (`window.rs:4274-4296`, `div.rs:2348-2364, 2850-2861`).
- **Unstable ids.** Use domain ids (`("task", task.id)`), not list indexes or fresh values per render
  (gpui-kit `coding-guides.md:250-274`).
- **Forgetting `cx.notify()`** after a mutation that changes rendering, or calling it unconditionally in `render`
  (redraw loop). `coding-guides.md:230-237`.
- **`Render` vs `RenderOnce`.** `Render::render(&mut self, &mut Window, &mut Context<Self>)` is an entity view
  with retained state (`element.rs:165-168`). `RenderOnce::render(self, &mut Window, &mut App)` plus
  `#[derive(IntoElement)]` is a value component rebuilt by its parent (`element.rs:181-184`). HorizonUI
  components (Card, Tag, Surface) are `RenderOnce`; screens, lists and anything that animates are entities.
- **Recreating entities in `render`.** Create them once in `new` and store the `Entity<T>`
  (`coding-guides.md:167-188`), or keep them in element state as Zeron does (`loaders.rs:201-213`).
- **Assuming `.child(entity)` caches.** It does not; use `.cached(style)` with a definite size (see Performance).
- **Expecting `.opacity()` to fade a group** as one layer. It fades each primitive (see disabled fade).
- **Using a border for a ring or hairline.** Borders take layout and paint above children (`style.rs:742-755`).
- **Expecting `overflow_hidden` to clip to rounded corners.** It clips the rect.
- **`h_flex` vs `v_flex` cross axis.** gpui-base `h_flex` centres, `v_flex` stretches (`gpui-base styled.rs:34-48`);
  a column inside a bare `h_flex` does not fill the row height (`coding-guides.md:529-543`).
- **Flex children that refuse to shrink.** Add `min_w_0()` / `min_h_0()` on the flexible child
  (`coding-guides.md:578-581`).
- **`cx.listener` vs `cx.processor`.** `listener` holds a weak handle (event callbacks); `processor` holds a strong
  one and returns a value (list row renderers) (`app/context.rs:246-268`).
- **`uniform_list` with variable rows.** It assumes equal heights; use `list()` + `ListState` and call
  `splice` / `remeasure_items` when rows change.
- **Negative margin on the last flex child** (a web `-mr-0.5`) collapses a shrink-wrapped parent in GPUI. Use
  padding on the parent instead.
- **Text widths round up to whole pixels** (`elements/text.rs:772`), so rows of chips drift ~1px per chip; size
  chip labels with `components::text::exact_line`.
- **`.absolute()` on a horizon `Card`/`Surface` is ignored** (Surface sets its root `relative` after caller
  styles): wrap it in an absolute `div`.
- **`ListState::bounds_for_item` inside a row renderer panics** (RefCell already borrowed). Record row heights in
  `on_children_prepainted` instead.
