# Infra: app setup, overlays, menus, lists, fields

Code: `crates/horizon-core/src/infra/` (`mod.rs` init + window root, `anchor.rs`, `overlay.rs`, `popover.rs`,
`tooltip.rs`, `menu.rs`, `list.rs`, `field.rs`). Behaviour tests: `crates/horizon-core/tests/infra.rs`. Gallery:
`kitchensink run infra`; stories `TextField/*`, `Tooltip/*` (`crates/kitchensink/src/{sections,stories}/infra/`).

Two reference patterns live here: the **overlay pattern** (copy `Popover`) and the **stateful component pattern**
(copy `TextField`). The stateless pattern is `references/components.md` (Button).

## App setup

```rust
gpui_platform::application().with_assets(horizon_core::Assets).run(|cx| {
    horizon_core::infra::init(ThemeOptions::new(ThemeName::Light).glass(true), cx);
    cx.open_window(options, |window, cx| {
        let app = cx.new(|cx| MyApp::new(window, cx));
        horizon_core::infra::window_root(app.into(), window, cx)      // -> Entity<gpui_base::Root>
    })?;
});
```

- `init`: bundled fonts + `Theme::init`, `gpui_base::init` (its globals and key bindings: Tab cycling, input keys),
  registers the overlay host as a gpui-base `Root` plugin, binds Escape (overlays) and the menu keys.
- `window_root`: gpui-base `Root` around a frame that paints `theme.color.window` and sets the base text style.
  The content is embedded **uncached**: cache your own panes (`entity.cached(..)`). A cache at the top would make
  every nested cache refresh whenever anything inside notifies (gpui `view.rs:484-511`).
- Overlays, tooltips and modal focus traps only work under this root.

## Overlay host (`overlay.rs`)

One per window. A stack of layers (floating panels and modals) plus one tooltip slot, each a `deferred(..)` draw
above the page. The host owns, for every layer:

| Concern | Rule |
|---|---|
| Placement | `Anchored` (anchor.rs): side + align + offset + align offset, flips to the opposite side when it does not fit, clamps 8px inside the window. Reads the anchor's bounds during its own prepaint (deferred draws prepaint after the page), so a panel follows a scrolling trigger in the same frame. |
| Outside press | One capture-phase mouse-down listener: from the top layer down, every layer the press is outside of closes, stopping at a layer that contains it (its panel, or a `keep_open_on` anchor such as the trigger), a layer with `close_on_outside_press(false)`, or a modal. The press still reaches what is under it (unless a modal scrim covers it). |
| Escape | Closes the top layer (`HzOverlays` key context on the root while anything is open). A focused text field with nothing to do lets Escape through. |
| Focus | Opening focuses `Overlay::focus(handle)` (or the layer), remembering the previous focus; closing restores it if focus was inside the closed layers. Closing several layers at once restores what the lowest remembered. |
| Modal | `Overlay::modal(view)`: full-window scrim (`theme.color.scrim`) that swallows the pointer, centre, edge or `TopOffset(fraction)` placement, gpui-base focus trap (gpui-base `Root` cycles Tab inside). |
| Nesting | Later layers paint above earlier ones (priority 1000 + 2·index; gpui-base popups use 100). A layer anchored inside another (a select in a popover, a submenu) closes alone on a press in its parent. |
| Toaster | `overlay::mount_toaster(view, ToasterCorner, window, cx)` / `unmount_toaster`: one view per window, 16px from a corner (`BottomRight`, `TopRight`, `BottomLeft`, `TopCenter`), painted above every layer (priority 50 000) and below the tooltip. Not in the stack: Escape and outside presses never close it, it never takes focus, a press inside it is not outside for the layers (web `ignoreToaster`). `horizon_feedback::Toaster::mount` uses it. |
| Text style | Layers, the toaster and the tooltip render with the window frame's base text style (sans, `base`, `fg`): the host sets it, since gpui-base `Root` plugins sit beside the frame, not inside it. Panels set only what differs. |

API: `overlay::open(Overlay, window, cx) -> Option<OverlayId>`, `overlay::close(id, ..)` (closes it and every layer
above), `close_all`, `is_open`, `open_ids`. `Overlay::anchored(&anchor, view)` / `Overlay::at(point, view)` /
`Overlay::modal(view)`, then `.placement(Placement {..})`, `.side(..)`, `.modal_placement(..)` (`Center`, `Top`,
`Right`, `Bottom`, `Left`, or `TopOffset(0.18)`: centred horizontally at its own size, its top 18% of the viewport
height down, the command palette), `.focus(&handle)`,
`.take_focus(false)`, `.keep_open_on(&anchor)`, `.close_on_outside_press(false)`, `.close_on_escape(false)`,
`.on_close(|reason, window, cx| ..)` (runs once, after focus was restored, with the host released: it may open or
close overlays).

Anchors: `Anchor::keyed(id, window, cx)` (element-state cell, stable while rendered) or `Anchor::new()` stored in an
entity; wrap the trigger in `anchor.track(element)` (adds no layout node).

## The overlay pattern: `Popover` (`popover.rs`)

Copy this for every floating component (DropdownMenu, Select, Combobox, HoverCard, DatePicker, ConfirmPopover):

1. **Trigger** wrapped in `Anchor::track`; the anchor lives in keyed element state.
2. **Open state** = the `OverlayId` in keyed element state (`window.use_keyed_state`), not a bool you sync: it is
   `Some` exactly while the layer is open, because `on_close` clears it whatever closed the layer.
3. **Content is an entity** (a small view) handed to `overlay::open`: the panel re-renders alone (highlight, hover)
   and nothing in the page re-renders while it changes.
4. **Activation through the control's own handler**: `trigger_with(|toggle| Button::new(..).on_click(move |_, w,
   cx| toggle.toggle(w, cx)))`, so keyboard activation (Enter/Space) works; `keep_open_on(&anchor)` so the press
   that toggles it closed is not also an "outside" press.
5. **Controlled / default open** are applied with `window.defer` after the frame (the host must not be updated
   while the window root renders, and the trigger needs painted bounds first).
6. Look: `elevation[3]` (`bg-hz-overlay shadow-hz-3`) on `radius.card`, `p-3`, 280px; menus use the tray.
7. `Popover::arrow(true)`: a 14×7 pointer in `overlay` fill on the panel edge facing the trigger, centred on it
   (clear of the rounded corners), its tip 8px from the trigger (panel offset 8 + 7, Radix). A canvas paints it from
   the panel's and the anchor's bounds of the same frame, so flips and clamps need no state.
8. `Popover::initial_focus(InitialFocus::{Panel, FirstTabStop, Handle(h)})`: what takes focus on open (Radix
   autofocus). `FirstTabStop` moves focus to the first tab stop inside the panel after its first paint (ConfirmPopover:
   Cancel). Closing returns focus to what had it (the trigger) when it was inside the panel.

## Tooltip (`tooltip.rs`)

`Tooltip::new(id, "Run tests").shortcut(["⌘", "R"]).side(Side::Top).child(trigger)`. One tooltip per window
(the host's slot), 400 ms delay, instant while another shows or within 200 ms of one hiding (web provider values),
hides on pointer leave or press. Pass-through placement: never takes the pointer. `.open(true)` pins the bubble
(stories). gpui-base's `TooltipOverlay` was not used: fixed 500/300 ms timings and render-time placement.

## Menus (`menu.rs`) and list rows (`list.rs`)

`open_menu(target, items, MenuOptions { highlight_first, keep_open_on, placement, on_close }, window, cx)` with
`MenuItem::{action, checkbox, radio, submenu, separator, label}` + `.icon / .shortcut / .disabled / .danger /
.on_select / .on_checked_change / .on_value_change`; submenu rows take `.default_open(true)` (web `defaultOpen`:
once the root painted, the row highlights and its submenu opens as a pointer-open, submenu rows unhighlighted,
focus on the parent level). Each level is a `MenuPanel` entity in its own layer.
Keys (key context `HzMenu`): Up/Down wrap and skip disabled rows, Home/End, Enter/Space select (or open a submenu),
Right opens / Left closes a submenu, Tab closes the menu, letters jump (typeahead, `list::Typeahead`), Escape
closes the top level. Selecting closes the whole menu, restores focus, then runs the item callback. One raised
highlight (`depth.highlight`) glides between rows over `dur-2` (frames only while it moves; none with reduced motion).

`ListRow` (36px, `px-2.5 gap-2 text-md`, highlighted = raised `depth.highlight` face, disabled 45%, danger text),
`GroupLabel` (mono caps xs subtle, 26px), `list::move_highlight / first_enabled / last_enabled` (roving
highlight), `list::row_highlight(height, cx)`. Lists own focus; rows are not tab stops.

## The stateful component pattern: `TextField` (`field.rs`)

```rust
let field = cx.new(|cx| {
    TextField::new("branch", window, cx)              // creates the gpui-base InputState entity + subscription
        .placeholder("Branch name").default_value("main").clearable(true)
        .on_change(|value, window, cx| ..).on_submit(|value, window, cx| ..)
});
// render: .child(field.clone())            update: field.update(cx, |f, cx| f.set_value("x", window, cx))
```

Rules that came out of building it:

- **Entity, created once** by the owner (in `new` / a section builder), never in `render`. Builders run inside
  `cx.new`; anything that needs `window` + the inner entity (default value, placeholder, editor colours) is stored
  and applied in the first `render` (`sync_editor`).
- **Wrap the behaviour, paint the look**: gpui-base `InputState` does editing, selection, IME, undo, clipboard;
  the field paints the `Well` around `Input::new(&state)` and projects theme colours with `set_editor_style`
  (placeholder `fg-subtle`, caret `fg`, selection `selection-text`) once per theme.
- **Report each logical change once**: subscribe to `InputEvent`; drop `Change` events whose text equals the last
  known value (gpui-base sends one after Enter); `set_value` (controlled updates) emits nothing, so owners never get
  their own value echoed back.
- **Re-render on focus changes yourself**: the field may sit in a cached view a focus change does not re-render;
  `InputEvent::Focus/Blur` → `cx.notify()`.
- **Disabled = no editor**: the field renders its text as plain `Text` (no hitbox, no tab stop) under the well's
  45% fade; gpui-base's own disabled mode would fade the text a second time.
- Callbacks `on_change/on_submit(&SharedString, &mut Window, &mut App)` and the same moments as
  `TextFieldEvent` for `cx.subscribe`.

## Well look (`field.rs` `Well`)

Rest: `bg well` + native inset shadows from `--hz-shadow-well` (inset 1px ring inside the box, top shade; dark
adds a 1px lit line below). Hover: `mix(well, fg, 8%)`. Focused: `bg surface` + 1px focus ring at 60% and 4px glow
at 16% as border layers outside the box (a GPUI spread shadow keeps the box radius; CSS grows it). Validation:
2px ring outside. Disabled: 45%. Heights: sm 26 / md 34 / lg 40 (density-aware), radius 10, `px-3 gap-2`, text md.
`Well::radius(r)` changes the corner radius (the focus outlines follow); `Well` is `Styled` and caller refinements
apply last (`Well::new(id).radius(theme.radius.card).h(px(48.)).px(px(16.))`, the command palette's search well).

## gpui-base: wrapped vs rebuilt

| Piece | Used | Why |
|---|---|---|
| `Root` + `RootPlugin` | wrapped | window root, Tab cycling, focus traps; the overlay host is a plugin |
| `focus_trap` | wrapped | modal layers |
| `input::InputState` / `Input` | wrapped | the whole text editing engine (IME, selection, undo) |
| `Popover` / `PopoverState` / `Popup` | rebuilt | one layer per popup with its own outside-press listener: no cross-layer dismissal order, no `keep_open_on` for nested anchors, trigger bounds captured a frame late |
| `Positioner` | rebuilt (same rules) | trigger bounds fixed at build time (one frame late when the host renders the panel), no align offset |
| `TooltipOverlay` | rebuilt | fixed 500/300 ms timings vs the web's 400/200, render-time placement |
| `Dialog` | rebuilt on `focus_trap` | its own deferred host per dialog, no shared stack with floating layers |
| `Select` / `Combobox` / menus | not used | menus need the glide highlight and submenu routing; Select/Combobox slices build on `MenuPanel`-style lists |
