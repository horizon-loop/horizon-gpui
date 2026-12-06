# Glass

Two opt-in switches, both off by default:

| Switch | What turns translucent | What shows through |
| --- | --- | --- |
| `ThemeOptions::glass` (window glass) | `theme.color.window`, `theme.color.chrome` | the desktop, blurred by AppKit (`WindowBackgroundAppearance::Blurred`) |
| `ThemeOptions::panel_glass` (panel glass) | `theme.panels`: menus, select / combobox / tag lists, popovers, hover cards, tooltips, the modal command palette, dialogs, sheets, the model picker | whatever lies under the panel, **tinted, not blurred** |

`GlassTuning` holds the alphas (`window_alpha`, `chrome_alpha`, `panel_alpha`) and the contrast guard, which raises
each alpha in 5% steps until `fg` keeps 4.5:1 and `fg_muted` 3:1 (a tooltip's ink 4.5:1). Window glass is guarded
against the worst desktop; panels against solid black and solid white, because nothing blurs what lies under them.
`ThemeOptions::reduced_transparency` (macOS "Reduce transparency", read once by `Theme::init`; `Theme::set_reduced_transparency`
later) resolves both to their solid fills, as horizon-zgx does.

An app turns panel glass on with:

```rust
horizon_core::infra::init(ThemeOptions::new(ThemeName::Dark).glass(true).panel_glass(true), cx);
// or at run time: Theme::set_panel_glass(true, cx);
```

Kitchensink: the title bar's **Glass…** panel (switch and alpha slider), `--panel-glass` on `run`, `measure` and
`shot`, and the stories `Glass/Menu`, `Glass/Popover`, `Glass/Dialog`, `Glass/Palette`.

## Why panels are tinted, not frosted

horizon-zgx (`horizon/depth.luau`, glass prototype) frosts panels two ways: a panel it shows in a window of its own
(menus, lists, popovers, tooltips) has AppKit's material behind it, and a panel inside the window (dialogs, sheets,
the palette) gets `backdrop_blur` (`horizon.blur.panel`, 6pt) of the app's own pixels. gpui-pre 0.3.7 has neither
for us:

- **(A) Panels as child windows** with `WindowBackgroundAppearance::Blurred`. `WindowKind::AnchoredPopup` is rejected
  on macOS (`gpui-pre-macos` `platform.rs:693-694`: `PopupNotSupportedError`). `WindowKind::PopUp` opens a
  non-activating `NSPanel` at `NSPopUpWindowLevel`, positioned in screen coordinates, whose blur view
  (`BlurredView`, material `Selection`, behind-window blending) would blur the app window behind it: real frost. What
  it costs: the blur view is the window's full rectangle (rounded panels need the content view's layer clipped to the
  radius through objc, as `kitchensink/src/glass_panel.rs` already reaches into `BlurredView`); the popup becomes key
  to take keys, so the main window turns inactive, or the main window keeps focus and forwards menu keys to an entity
  rendered elsewhere; outside presses, Escape, nesting and focus return (`infra/overlay.rs`) span two windows; anchored
  placement (`infra/anchor.rs`) must map to screen coordinates, measure content before opening and follow a moving
  window; and headless shots cannot show it. A rewrite of the overlay host, not a theme option.
- **(B) A backdrop-blur primitive in a patched gpui.** The real fix, and the same for popups and dialogs. Work:
  1. `gpui-pre` `scene.rs`: a `BackdropBlur { order, bounds, content_mask, corner_radii, sigma }` primitive and its
     `PrimitiveBatch` variant (batches never merge across it); `Window::paint_backdrop_blur(bounds, radii, sigma)`.
  2. `gpui-pre-apple` `metal_renderer.rs` `draw_primitives_to_texture`: on that batch end the encoder (as `Paths`
     already does, `:688-716`), blit the drawable's region under `bounds` (plus 3σ) into a scratch texture (the layer
     is already `framebuffer_only(false)`, `:166`), blur it (`MPSImageGaussianBlur`, or a two-pass shader), reopen
     the encoder with `MTLLoadAction::Load` and draw the blurred texture as a rounded-rect sprite clipped to
     `content_mask`. Every panel's translucent face then paints over it, as now.
  3. `gpui-pre-wgpu` (Linux, Windows) and `gpui-pre-web`: handle the new batch, at first as a no-op (tinted panels,
     as today).
  4. Depend on it: vendor the patched crates (or a git fork) and add `[patch.crates-io]` for `gpui-pre`,
     `gpui-pre-apple` and `gpui-pre-wgpu` to this workspace **and to every app's workspace root** (Apollo too):
     Cargo applies `[patch]` only from the root, and `gpui-base` pins `gpui-pre =0.3.7`, which the patch replaces.
  5. Here: `Surface::panel` paints the blur under a glass face (`Panels` gains `blur: f32`, `GlassTuning` a `blur`
     knob, zgx's 6pt), and panel alphas drop towards zgx's (0.80 dark / 0.84 light), since the guard's worst case
     becomes the blurred average instead of a sharp black or white area. Headless shots then show the frost.

  Cost per frame with a panel open: one encoder split, one blit and one blur of the panel's area.
- **(C) Translucent fills** (shipped): `Panels` holds each panel's recipe with face and edges at the glass alpha;
  `Surface::panel(true)` clips the drops around all four sides of a translucent face and paints them beside the base,
  so a scrolling list or a clipped dialog keeps its shadow. Over window glass the panels show the desktop the window
  already blurs; over the app they show its content, sharp, at 1 − alpha.
