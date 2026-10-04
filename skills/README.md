# Agent skills

| Skill | Origin |
| --- | --- |
| `horizon-gpui/` | Ours. HorizonUI on plain GPUI: ground truth, performance rules, check loop. |
| `gpui-kit/` | Copied unchanged from [longbridge/gpui-kit](https://github.com/longbridge/gpui-kit) `skills/gpui-kit` |
| `gpui-kit-design-guides/` | Copied unchanged from [longbridge/gpui-kit](https://github.com/longbridge/gpui-kit) `skills/gpui-kit-design-guides` |

Upstream snapshot: commit `4c7f1350331562436df868c55ac33bebc4c6406c` (2026-10-04), copied 2026-10-04.

## License

The two `gpui-kit*` directories are Copyright 2024–2026 Longbridge, licensed under Apache-2.0
([`LICENSE-APACHE`](LICENSE-APACHE), copied from upstream). Upstream also offers its website documentation prose under
CC BY 4.0 ([`LICENSE-DOCS.md`](LICENSE-DOCS.md)); `gpui-kit/references/coding-guides.md` is a verbatim copy of
`https://gpui-kit.com/docs/coding-guides.md`. No modifications were made. Upstream has no NOTICE file.

## Install for agent sessions

```sh
for s in gpui-kit gpui-kit-design-guides horizon-gpui; do
  ln -sfn "$PWD/skills/$s" ~/.agents/skills/$s
done
```

## Refresh the gpui-kit copies

```sh
git clone --depth 1 --filter=blob:none --sparse https://github.com/longbridge/gpui-kit /tmp/gk
git -C /tmp/gk sparse-checkout set skills
rm -rf skills/gpui-kit skills/gpui-kit-design-guides
cp -R /tmp/gk/skills/gpui-kit /tmp/gk/skills/gpui-kit-design-guides skills/
cp /tmp/gk/LICENSE-APACHE /tmp/gk/LICENSE-DOCS.md skills/
git -C /tmp/gk log -1 --format='%H %cd' --date=short   # update the snapshot line above
```

Check that the gpui-kit pin in `Cargo.toml` (`gpui-pre`, `gpui-base`) still matches what the new skill text describes.
