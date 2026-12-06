# Agent instructions

Read the `horizon-gpui` skill (`skills/horizon-gpui/SKILL.md`) before touching any UI in this repo.

## Versions

**NEVER raise the MAJOR or MINOR version without Andrei's explicit consent**: not in `Cargo.toml`, a tag, a release
or a changelog heading. On 0.x the minor is the release line (0.4 → 0.5 needs his yes). Patch bumps need no question.

## Padding is checked, not suggested

Every layout change follows `skills/horizon-gpui/references/padding.md` (P1–P11). In short:

- Spacing values come from 0 2 4 6 8 10 12 16 20 24 32 40 48. Anything else carries `// optical: <why>` or
  `// web: <source>` on its line or the line above.
- Containers of controls (trays, toolbars, wells, tracks, groups) pad all four sides equally.
- `inner radius = outer radius − padding`; pills go in pills.
- A container's padding is at least the gap between its children.
- One-line content is centred by a height from the control scale, not by vertical padding.
- Text keeps ≥ 8px from any filled or bordered edge (cards 16, panels and dialogs 20).

Before writing a container, state its padding, gap, height, radius, child radius and the radius arithmetic. A new
container component ships with a padding audit test (`horizon_core::audit`, example
`crates/horizon-actions/tests/padding.rs`).

Done means these pass, then you looked at the 2x shot:

```sh
export CARGO_TARGET_DIR=/tmp/hz-target/<YourAgentName>
cargo test -p horizon-core --test spacing_scale
cargo test -p horizon-<cat>
```

## Depth (HorizonUI 1.1)

One raised tray, at most one raised and one sunken element inside it, ghosts for the rest, never depth inside depth.
See "HorizonUI 1.1: soft depth" in the skill.
