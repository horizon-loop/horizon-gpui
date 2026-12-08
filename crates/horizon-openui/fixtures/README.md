# OpenUI Lang: HorizonUI's library and conformance suite

What every HorizonUI OpenUI Lang client matches: the web's (`@horizonloop/a2ui/openui`), and the SwiftUI, Compose, GPUI and
zgx clients in their own repositories. Each repository keeps a copy of this folder and runs it.

| Path | What | Made by |
| --- | --- | --- |
| `library.json` | HorizonUI's component library as a lang-core `LibrarySpec`: `horizonOpenUILibrary.toSpec()`. The model's system prompt is built from it, the SwiftUI library exports exactly it, and the ports load it as their parser's library. | `npm run openui:spec` |
| `fixtures/` | The nine A2UI fixtures as OpenUI Lang programs, whole and streamed, with lang-core's results. | `npm run openui:fixtures` |
| `spec-1.0/` | OpenUI's own conformance cases for spec 1.0 (59 cases, MIT), unchanged. | vendored, see below |
| `UPSTREAM.json` | The OpenUI commit `spec-1.0/` comes from, and `langCore`: the lang-core version that wrote `fixtures/*/expected.json`, which every port tracks. | by hand |

Both generated parts fail `tests/openui` while stale; `-- --check` on either script checks without writing.

## Layout and how to run it

`fixtures/` and `spec-1.0/` use the layout of OpenUI's spec, Appendix B: a `library.json`, then `<area>/<NNN-name>/` with
`input.oui` or `chunks.json`, and `expected.json`. Any Appendix B runner reads both; point it at the folder. The details
(how the tree is summarized, how results compare, editing and validation cases) are in `spec-1.0/README.md`.

A client passes when, for every case, its canonical JSON at stream end (`root`, `errors` as `{ code, statementId }`,
`unresolved`, `orphans`, `incomplete`, `state`) matches `expected.json`: `errors` as a multiset, `unresolved` and
`orphans` as sets, the rest exactly. A `chunks.json` case is pushed chunk by chunk, then the stream ends; the result and a
batch parse of the joined chunks must both match. The bindable props are the ones whose signature in `library.json`
prints `$binding<…>`.

The web runs them in `tests/openui/conformance.test.ts` through `scripts/openui-conformance.ts`, which follows OpenUI's
reference runner (`packages/lang-core/src/__tests__/conformance.test.ts`).

## HorizonUI's fixtures

`fixtures/program/` holds each A2UI fixture (`a2ui/fixtures`, `a2ui/parity/fixtures`) as one program;
`fixtures/streaming/` holds the same programs cut per line, in the middle of a string, and after each opening bracket.
`scripts/openui-convert.ts` writes the programs; nothing converts A2UI at run time. OpenUI Lang has no data model, so:

- Data bindings are resolved against the stream's final data and written in place; a template's children are written
  once per item.
- `formatCurrency` and `formatDate` are written as their result in de-DE, the locale the A2UI fixtures are shot in, as
  `@a2ui/web_core` formats them: `0,63 $`, `Mo Feb 2, YYYY 3:17 PM` (its pattern language leaves `YYYY` as text).
- An input's checks become OpenUI validation rules (`required`, `email`, `regex` as `pattern`, `length` as
  `minLength`/`maxLength`, `numeric` as `min`/`max`). Their messages have no OpenUI form: OpenUI's validators word their
  own. A Button's checks are left out.
- A2UI events become `@ToAssistant(name, context)`.

## Updating

- **lang-core moves:** set the version in the root `package.json` and `packages/a2ui` (react-lang), then `npm run
  openui:spec && npm run openui:fixtures`, and set `langCore` in `UPSTREAM.json` (`tests/openui` checks it against the
  installed version). The diff in `library.json` and `fixtures/` is what every port then has to match.
- **The spec cases move:** replace `spec-1.0/` with the new commit's `spec/fixtures/1.0` and its `LICENSE`, and record the
  commit in `UPSTREAM.json`:

  ```sh
  git -C <openui checkout> archive <commit> spec/fixtures/1.0 | tar -x -C openui/spec-1.0 --strip-components=3
  ```
