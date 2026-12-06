# Padding rules (strict)

Agents keep shipping cramped or lopsided padding: text 4px from a filled edge, a tray that pads 12 sideways and 4
vertically, a pill button inside a rounded rectangle whose corner pinches it, a gap between keys wider than the tray's
own edge. These rules are not taste. Each one has a check, and UI work is not done until the checks pass **and** you
have looked at the 2x shot with the rules in hand.

Before writing a container, state its numbers in your answer: padding, gap, height, radius, child radius, and the
arithmetic `outer radius − padding = inner radius`. If you cannot fill that line in, the layout is not designed yet.

## P1. Use the scale

Padding, gap and margin come from **0 2 4 6 8 10 12 16 20 24 32 40 48** px. Nothing else.

Write them through `sp(n)` (`horizon_core::sp`), not `px(n)`: `n` is the regular-scale value and `sp` scales it by the
theme's `Scale` (×0.875 small, ×1.125 large, half-px rounding; regular returns `n`). Literal icon boxes and fixed
heights (`.size(sp(16.))`, `.h(sp(28.))`) too. Heights from `theme.space`, radii from `theme.radius` and the menu tray
padding `theme.inset.tray_pad` are already per scale: wrap those in `px(..)`, never `sp(..)`.

| Relationship | px |
| --- | --- |
| Optical nudge (icon on a text baseline, cancel a child's built-in padding) | 1–2, marked |
| Inside one control: icon ↔ label, label ↔ shortcut | 6–8 |
| Between ghost keys in a toolbar | 4 |
| Between buttons, chips, fields in one group | 8 |
| Container edge → its controls: segmented track, sm tray, md tray | 3 (web, marked), 6, 8 |
| Row horizontal padding (list, menu, table rows) | 10–12 |
| Card, popover, menu body | 16 |
| Panel, sheet, dialog body | 20–24 |
| Between sections | 24–32 |

A value off the scale needs its reason on the line or the line above: `// optical: <why>` or `// web: <source>`.
**Check:** `cargo test -p horizon-core --test spacing_scale`.

## P2. Containers of controls pad every side the same

A tray, toolbar, well, segmented track, button group, chip group, or an input with buttons inside pads all four sides
equally: `.p(px(n))`, never `.px(a).py(b)` with `a ≠ b`. Its height is the child height + 2n; never give it a fixed
height and a different vertical padding.
**Check:** `audit::PaddingRule::uniform()`.

## P3. Corners are concentric

`inner radius = outer radius − padding`. Pill inside pill is concentric by construction (`TrayRadius::Full`, round
keys, pill buttons). Square keys (`radius.key` 8) go in trays of `radius.tray` 16 with padding 8. Never put a pill
inside a rounded rectangle whose `radius − padding` is smaller than the pill's half height: the pill's ends bulge into
the corner (the "pinched" look). If the arithmetic gives less than 4, make the container a pill or give it more
padding.
**Check:** `audit::PaddingRule::uniform()` (concentric is part of it).

## P4. The edge is roomier than the gap

A container's padding is at least the typical gap between its children. Spacing grows outward: inside a control <
between controls < container edge < between sections. Equal gaps mean equal relationships; a wider gap means a new
group (a separator, a section), never an accident.
**Check:** `boundary_over_gap` in every `PaddingRule`.

## P5. Centre one-line content with height, not padding

Single-line rows and controls take a height from the control scale (`space.control_sm/md/lg`, `space.key`,
`space.list_row`, `space.row`) and `items_center`. No `py` to fake a height. Top inset equals bottom inset to the half
pixel. Icons sit in a fixed square slot so labels do not move when icons change.
**Check:** `PaddingRule::control()` or `PaddingRule::row()` (`centred_y`).

## P6. Text controls: even sides, enough room

Pill buttons, chips and tags: leading = trailing. With a leading icon the icon side may be 2–3px tighter, marked
`// optical:`. Horizontal padding ≥ 0.4 × height (26 → 10, 30 → 12, 36 → 16). Icon-only controls are square
(width = height) and take no padding at all.
**Check:** `PaddingRule::control()` (`centred_x`).

## P7. Text never crowds a surface edge

Text inside anything filled, bordered or raised keeps ≥ 8px horizontally from the edge; cards ≥ 16 (compact
`CardPadding::Sm` cards in dense grids: 12); dialogs, sheets and panels ≥ 20. A tooltip is the only small exception
(8 × 4).

## P8. One owner per space

Padding belongs to the component, gaps belong to the parent. Do not double it: a card inside a padded panel does not
add the panel's inset again; a list's rows own their horizontal padding and the list adds none; a scroller and its
content do not both pad.

## P9. No negative margins to fix padding

Remove the extra space where it is made. A negative margin is allowed only to cancel a child's own built-in padding for
optical alignment, and is marked `// optical:`.

## P10. Return to the parent's spine

Children of a padded container start on the container's content edge. Headers, rows and footers of one surface share
one leading inset; a nested level ends back on its parent's edge, not a few pixels off.

## P11. Floating layers keep their distance

Floating trays, toasts and popovers sit ≥ 16px from the window edge (24 for bottom toolbars) and ≥ 8px from their
anchor, measured from every edge and from a rounded corner's curve, not just its bounding box. Only floating bars get
a tray: keys docked in chrome (title bar, panel header, status bar) sit bare on it, so there is no tray to crowd the
window corner.

## Checks

1. **Scale lint** (P1): `cargo test -p horizon-core --test spacing_scale`.
2. **Padding audit** (P2–P6) in the component's tests: paint it on the test platform, read bounds with
   `cx.debug_bounds(..)`, call `horizon_core::audit::assert_padding(name, outer, items, rule)`. Trays tag themselves
   `hz-tray`, keys `hz-key:<id>`; tag other parts with `.debug_selector(|| "..".into())` (a no-op in release builds).
   Every new container component gets one. Example: `crates/horizon-actions/tests/padding.rs`.
3. **Look** at `kitchensink shot <Comp/Story> out.png` at 2x, zoomed, with P3, P5 and P7 in mind: corners follow
   each other, one-line content is centred, no text near an edge. A failed rule found by eye gets a test.
