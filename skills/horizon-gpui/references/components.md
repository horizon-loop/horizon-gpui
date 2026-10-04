# Writing a HorizonUI component (stateless pattern)

The reference is `Button` / `IconButton`: `crates/horizon-core/src/components/button.rs`, its tests
`crates/horizon-core/tests/button.rs`, its stories `crates/kitchensink/src/stories/basics/button.rs`. Copy that
shape for every component that keeps no state of its own (most of them). Stateful components (text input, select,
anything with retained internal state or animation) follow `references/infra.md` (TextField).

## Shape

```rust
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,                      // stable domain id, required for anything interactive
    label: Option<SharedString>,
    variant: ButtonVariant,             // web prop names, snake_case; enums `#[derive(Default)]` at the web default
    size: Size,                         // shared enums from core: Size, Tone, ControlState
    state: Option<ControlState>,        // static hover/pressed/focused look for mocks (web `state`)
    disabled: bool,
    on_click: Option<Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
    style: StyleRefinement,             // `impl Styled` so callers can add `.flex_1()`, `.w(..)`
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self { .. }  // required props only
    pub fn variant(mut self, variant: ButtonVariant) -> Self { self.variant = variant; self }   // one builder per prop
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { .. }
}

impl Styled for Button { fn style(&mut self) -> &mut StyleRefinement { &mut self.style } }

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = (!self.disabled).then(|| interaction::focus(&self.id, window, cx));   // before borrowing theme
        let theme = cx.theme();                                                           // colours resolved here
        let mut base = div().id(self.id) /* layout from the web classes */ ;
        base.style().refine(&self.style);                                                 // caller styles last
        Surface::on(base, theme.depth.key.clone(), radius) /* + states, see below */
    }
}
```

Rules that came out of building Button (each cost a failed run once):

- **Borrow order.** `interaction::focus`, `motion::isolated`, `exact_line*` need `&mut App` / `&mut Window`; call
  them before `let theme = cx.theme()` (which borrows `cx`), or copy the few theme values you need first.
- **Text width.** Chip-like labels (buttons, badges, tags, kbd) use `components::text::exact_line_with(text, size,
  family, weight, window)`: GPUI ceils text widths to whole px, CSS keeps the fraction, and rows of chips drift.
  Pass the family/weight the enclosing element sets (the render-time text style does not carry it yet).
- **Interactive needs an id** (`div().id(..)`): `.on_click`, `.active`, `.hover` repaint and focus all hang off
  element state.
- **Never a border for rings or hairlines** (it takes layout): `Surface` paints rings as spread shadows and
  focus rings as an outside layer; `interaction::focus_ring(radius, color)` on plain elements.

## States without view state

Nothing in a stateless component stores hover or press. Use GPUI's element styles; they notify the owning view
only on transitions.

| Look | How |
| --- | --- |
| Hover tint on a tactile face (keycap) | `Surface::hover_overlay(c.hover)` (a `group_hover` wash layer) |
| Pressed keycap: `key` → `key_down` + sink 1px | `Surface::active_depth(&theme.depth.key_down, true)` |
| Filled brightness (`hover:brightness-95`, `active:brightness-90`) | `hover_overlay(alpha(BLACK, .05))`, `active_overlay(alpha(BLACK, .1))` |
| Flat fills (soft/ghost) | `.hover(|s| s.bg(..).text_color(..))`, `.active(|s| s.bg(..))` on the base |
| Opacity (primary) | `.hover(|s| s.opacity(0.9)).active(|s| s.opacity(0.8))` |
| Elevation up on hover (Card) | `Surface::hover_depth(&depth)` |
| Static `state` (mocks) | resolve the same look once: `Surface::overlay(Some(wash))`, `.sunk(true)`, `.opacity(..)` |
| Disabled | `Surface::faded(Some(0.45))` (one quad, no shadows: GPUI has no group opacity); flat: `.opacity(0.45)`; no `on_click`, no focus handle, `CursorStyle::OperationNotAllowed` |
| Focus ring | `interaction::focus(&id, window, cx)` → `.track_focus(&focus.handle)` + `Surface::focus_ring(focus.visible.then_some(c.focus_ring))` |

Apply live styles only when the control is enabled, idle and has no static `state` (Button's `live` flag).

**Keyboard activation is free:** a focused element with `.on_click` gets Enter/Space clicks from GPUI itself
(`gpui elements/div.rs:3010-3075`). Don't add key handlers for activation.

**Not a tab stop** (rows of a list that owns focus: DataGrid row checkboxes, per-row icon buttons):
`Checkbox::tab_stop(false)`, `Button::tab_stop(false)`, `IconButton::tab_stop(false)` render without a focus handle
(web `tabIndex={-1}`), still clickable; paint the list's focused look with `.state(ControlState::Focused)`.

**Per-corner radius** (attached groups, split buttons): `Button::corners(Corners<bool>)` /
`IconButton::corners(..)` square the corners that are `false`; on a `Surface`, `Surface::corners(..)`, and
`surface::round_corners(element, radius, corners)` for a plain element or a layer that must follow (every
Surface layer, washes, split face, faded and focus rings, uses it).

**Styled forwarding:** `IconButton` is `Styled` (refines the inner button). A caller `.text_color(..)` holds in
every state, ghost hover included (web `text-current hover:text-current`, the Banner's dismiss button).

**Controlled values** (checkbox, switch, toggles): `checked(value)` + `on_change(|next: &T, window, cx| ..)`; the
owner stores the value and re-renders. The component never keeps a second copy (gpui-kit `coding-guides.md:215`).

## Anything that animates

Spinner, shimmer, pulses: an isolated cached view via `motion::isolated(id, style, window, cx, init, update)`,
where `style` gives a definite size (`.size(..)` or `.absolute().inset_0()`). In the view's `render`, check
`motion::reduced(cx)` first and render the resting state with no animation (0 frames); otherwise
`with_animation(.., Animation::new(..).repeat(), ..)`. Rotation: one svg + `Transformation::rotate`. Never
animate by notifying from `render`. Key the isolated view under the component's id
(`(id.clone(), "shimmer").into()`, an `ElementId::NamedChild`): a `RenderOnce` renders outside its own element's
id scope, so a bare `"shimmer"` would be shared by two sibling buttons. See `components/spinner.rs` and Button's
`shimmer`. Gallery demos with animations keep them behind a play toggle, so the page idles at 0 frames.

## Assets

Icons: `Icon::new(IconName::X).size(px(..)).color(..)`; `IconName` is the full web set under the web names
(`IconName::Close`, `IconName::Error`, ..). `.stroke(2.4)` draws another stroke width (web `strokeWidth`, Timeline
nodes), `.filled(true)` fills the shapes with the tint too (web `fill-current`, a pinned pin): both load the variant
path `icons/<file>[@<stroke>][@fill].svg` (`IconName::variant_path`, interned once per variant), which `Assets`
serves with the SVG rewritten, so each variant still loads and rasterizes once. Own glyphs (an svg the component
needs) go in
`components/<name>.svg` and the `GLYPHS` table in `assets.rs` (path `horizon/<name>.svg`), loaded with
`svg().path(..)`: rasterized once per size into the atlas.

## Checklist per component

1. Read the web source (`horizon-ui/src/components/**`) and its GPUIX port; map each class.
2. `RenderOnce` component as above; export it from the crate root and its `prelude`.
3. Stories: one `Story` per web preview export (`.design-sync/previews/<Comp>.tsx`), same content, `width`/`height`
   = the web story box (shoot the web story to read it). `DarkTheme` stories paint `c.canvas` themselves; compare
   them in dark only.
4. Gallery section rows (short rows; stateful demos keep entities created once in the builder).
5. Behaviour tests in `tests/<comp>.rs`: pointer activation, Enter/Space (`press` helper in `tests/button.rs`:
   `simulate_keystrokes` sends key-downs only, GPUI clicks on key-up), disabled, controlled value flow, focus.
   Set the theme with `cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light)))` (no font registration).
6. Fidelity: `fidelity/run.sh <slot> Comp/Story,..` ≤ 5% or explained; look at the sheets.
