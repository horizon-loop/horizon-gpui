# Changelog

## 0.4.9 — 2026-12-10

### Security

- `horizon-a2ui-core`, `horizon-a2ui` and `horizon-openui` require `serde_json` 1.0.157 or later, which fixes
  RUSTSEC-2026-0649 and RUSTSEC-2026-0650. `cargo update -p serde_json` brings an app's lockfile up to it.

## 0.4.8 — 2026-12-08

### Added

- `horizon-openui`: OpenUI Lang on GPUI. A model writes a UI as an [OpenUI Lang](https://www.openui.com) program
  with HorizonUI's library (horizon-ui's `openui/library.json`, the web's `@horizonloop/a2ui/openui`: 67 components,
  root `Column`), and the crate parses, evaluates and draws it with the renderers `horizon-a2ui` draws A2UI with.
  `OpenUiSession` takes the reply as it streams (`update(text, streaming)`, `append`, `finish`) and sends the host's
  `OpenUiHost` the user's actions (`continue_conversation`, `open_url`, custom actions; a press of an action prop is
  labelled `<Component>.<prop>`, as on the web), the state after each edit, and the errors for the model once the
  stream has ended; `Query` and `Mutation` call the host's `OpenUiTools`. `OpenUiSurface` draws a session;
  `horizon_openui::library()` is HorizonUI's library. Two-way props bind to `$variables`, validation rules show their
  first failing rule once the user has changed a field, and components inside list items draw (Tabs panels,
  Accordion sections), as do Blueprint flows.
- The parser and runtime (`horizon_openui::lang`, no GPUI) are a Rust port of lang-core 1.3.0 with HorizonUI's
  fixes reported upstream (thesysdev/openui #1880, #1881): a plain list of actions is data, and an object with a
  `steps` list keeps its fields. It passes OpenUI's 59 spec 1.0 cases, their 12 interaction cases, and HorizonUI's 36
  OpenUI fixtures, whole and streamed, in `cargo test -p horizon-openui`.
- `horizon-a2ui`: `A2uiSurface::with_tree` draws another runtime's node tree with the A2UI renderers; a `Node`'s
  `source` (`NodeBinding`) takes its two-way props and actions. A2UI surfaces draw as before.
- Kitchensink: the `OpenUI/<Fixture>` stories (the nine HorizonUI fixtures in the A2UI stories' frames) and
  `OpenUI/RunSummaryStreamed`.

### Changed

- `horizon_a2ui::render::Node` has a new public field, `source`. Code that builds a `Node` with a struct literal
  needs to set it (`source: None`); code that gets nodes from a surface is unaffected.

### Fixed

- `horizon-a2ui`: a `Row` without weights lays out a single-line `TextField` (or a column holding one) at the web
  input's 190px width (24 more with a leading icon, 28 with the clear button) instead of its text's width, then
  shrinks it in proportion when the row is full, as the web's row does. Rows with weights are unchanged.

## 0.4.7 — 2026-12-08

### Fixed

- `horizon-shell` `TitleBar` and `StatusBar` fill the width they are given. In an `AppFrame` the title bar's run
  widget and keys (Ask Apollo, Search, Settings) and the status bar's right items now sit at the right edge at any
  window width, instead of bunching up next to the left group. Apps that wrapped the bars in a full-width box to work
  around it no longer need to.
- `horizon-agents` `PermissionPrompt` (and the A2UI `PermissionPrompt`): a command longer than the tray wraps inside
  its box, monospace, and the prompt grows taller, so the whole command shows. It used to be cut off at the right
  edge. A long action summary wraps beside the tool name too, instead of running past the tray.
- Kitchensink: the `PermissionPrompt/LongCommand` story.

## 0.4.6 — 2026-12-07

### Added

- `horizon-agents` `Question`: picking Tell me more opens a text field under its row for what the user wants
  explained (`default_more_text`, `on_more_text_change`, `set_more_text`, `more_text`); picking another option closes
  it. `more_placeholder` sets its placeholder (default "What should the agent explain?"), `submit_label` the send
  button's label (default "Send answer"); while Tell me more is the pick the button reads "Ask".
- `horizon-a2ui`: the A2UI `Question` draws the field and binds `moreText` two-way (typing writes it, a data model
  write reaches the field), and takes `morePlaceholder` and `submitLabel`. A surface without them renders as before.
  `horizon-a2ui-core`: the vendored HorizonUI catalog matches `@horizonloop/a2ui` 0.4.14 (`Question` `submitLabel`).
- Kitchensink: the `Question/TellMeMore` story and a Tell me more demo in the agents section.

## 0.4.5 — 2026-12-07

### Changed

- `horizon-a2ui-core`: the vendored HorizonUI catalog matches `@horizonloop/a2ui` 0.4.13. `Question` accepts
  `moreText` and `morePlaceholder` (the Tell me more field), so a renderer that validates against the catalog, such as
  `horizon-a2ui-tui`, takes surfaces that carry them. The GPUI `Question` doesn't draw the field yet: it ignores the
  two props and answers Tell me more at once, as before.

## 0.4.4 — 2026-12-06

### Changed

- `horizon-a2ui-core`: the A2UI 1.0 protocol core (messages, processor, data model, bindings, functions, checks,
  catalogs, locale) moves out of `horizon-a2ui` into its own crate with no GPUI dependency, so a renderer on another
  toolkit (the terminal renderer `horizon-a2ui-tui`) can use it. `horizon-a2ui` depends on it and re-exports its
  modules and types: every `horizon_a2ui::…` path stays as it was. The A2UI conformance suites and the Basic Catalog
  examples now run in `horizon-a2ui-core`.

## 0.4.3 — 2026-12-06

### Added

- Panel glass (opt-in, off by default): `ThemeOptions::panel_glass` / `Theme::set_panel_glass` make floating panels
  translucent: menus, select / combobox / tag lists, popovers, hover cards, tooltips, the modal command palette,
  dialogs, sheets and the model picker. Their looks come from the new `Theme::panels` (`horizon_core::Panels`), the
  library's recipes while it is off, so default rendering is unchanged. `GlassTuning::panel_alpha` (0.85) sets the
  faces' alpha; the contrast guard raises it per panel until its text stays readable over solid black and white.
  GPUI has no backdrop blur, so panels tint what lies under them (`docs/glass.md`: why, and the path to real blur).
  `Surface::panel` paints a translucent panel's drops around all four sides, beside the base.
- `ThemeOptions::reduced_transparency` / `Theme::set_reduced_transparency`: window and panel glass resolve to solid
  fills; `Theme::init` reads the macOS "Reduce transparency" setting into it.
- Kitchensink: panel glass switch and alpha slider in the **Glass…** panel, `--panel-glass` on `run`, `measure` and
  `shot`, and the `Glass/Menu`, `Glass/Popover`, `Glass/Dialog`, `Glass/Palette` stories.

## 0.4.2 — 2026-12-06

### Fixed

- Chat messages follow the UI scale: their padding, gaps, the user bubble, the system pill and the tool-call card were
  fixed pixels in 0.4.1, so they stayed at regular size inside a small or large theme.
- A long system message wraps and stays centred inside its pill instead of overflowing it.

## 0.4.1 — 2026-12-06

### Added

- UI scale (web `HorizonProvider` `scale`, after macOS control sizes): `horizon_core::Scale { Small, Regular, Large }`,
  `ThemeOptions::scale`, `Theme::scale`, `Theme::set_scale` (redraws every window; menus, popovers and tooltips
  follow). Regular is unchanged. Small and large take the web tables for control and row heights (per density), radii,
  tray padding (`Theme::inset.tray_pad`: 8 / 4 / 8) and text (small md 13/18; large xs–md 12/16, 13/18, 14/20,
  15/22), and scale padding, gaps, margins, icon boxes and fixed sizes by ×0.875 / ×1.125 (`horizon_core::sp`,
  `Theme::sp`). A2UI surfaces follow the app theme's scale, like density. Kitchensink: a Small / Regular / Large
  switch in the title bar and `--scale` on `run`, `measure` and `shot`.

## 0.4.0 — 2026-12-03

No code changes since 0.3.1. The version joins the other HorizonUI libraries on the 0.4 line (`@horizonloop/ui` and
`@horizonloop/a2ui` 0.4.0, horizon-native 0.4.0, horizon-zgx v0.4.0).

## 0.3.1 — 2026-12-03

### Added

- `horizon_core::components::text::web_text` (and `web_baseline_shift`, moved there from `horizon-text`): a text
  leaf painted on Chromium's baseline, without changing its layout. `Markdown::inherit_color`: text in the
  surrounding colour (web `text-inherit`).

### Fixed

- `horizon-a2ui`, against horizon-ui's renderer: Row, Column and List gap 12 (the web's `gap ?? 3`, was 8), a Row
  centres its children by default, List is a plain (horizontal: wrapping) flexbox, Icon draws in `fg`, ChoicePicker
  chips are ToggleButtons, DateTimeInput's glyph trails in sans text, Tabs keeps a (empty) panel per inactive tab.
- `horizon-a2ui` DateTimeInput shows the locale's short date and time as Chromium's input does (`24.12.2026`,
  `12/24/2026, 02:30 PM`; was ISO), reads that form or ISO back and writes ISO. `horizon_a2ui::locale`: the formatter
  and the locale, `HORIZON_LOCALE` (BCP 47 or POSIX) or the system's (macOS: the current `NSLocale`, region settings
  included; elsewhere `sys-locale`).
- PermissionPrompt keeps the description's gap when it has none, as the web's empty `div` does, and its command's `$`
  takes its exact advance.
- Question's option labels take their exact advance (the star and description no longer sit up to 1px right).
- `CodeText` (code blocks, editor, diff and review rows) puts glyphs on Chromium's baseline (`web_baseline_shift`)
  and draws line-throughs where Blink does.
- Inline code is 12px mono with 4px pads in 12, 13 and 14px prose (Markdown and ReviewFinding/thread `InlineText`):
  a second scaled font, "JetBrains Mono Inline 13", and a 4px pad glyph in both scaled fonts.
- Text sits on Chromium's baseline everywhere (`Text`, `exact_line`, and every component's text leaves through
  `web_text`): GPUI centres a line's exact font metrics where Blink rounds the ascent and descent and floors the
  half-leading, which put Inter 12/16 a device pixel low and 13/18 a device pixel high. Text fields keep gpui-base's
  placement, and lines shorter than their font (`leading-none`, Avatar initials) keep GPUI's centring, where the web
  lands too. Blueprint's canvas text applies the rounding at its CSS size, before the zoom (`zoomed_web_text`).
- `horizon-a2ui`: a markdown `Text` takes its surrounding colour as the web's does (muted in a tab panel).
- Blueprint's edge labels: the ring scales with the zoom, the label takes its exact advance, and a faded (next step)
  chip no longer shows its ring through the fill.
- Question: the Gains/Costs captions sit on their line's baseline (were 1px high); "Tell me more" takes its exact
  advance.
- Sidebar: a parent's nested rows follow it with no 2px margin, as the web's `ul` does.

## 0.3.0 — 2026-12-02

### Added

- `horizon-a2ui`: A2UI 1.0 on GPUI. `MessageProcessor` (the protocol core), `A2uiSession` and `A2uiSurface` draw
  agent-sent surfaces with the Basic Catalog and the HorizonUI catalog. Depend on it from the same tag as `horizon`.
- Blueprint, Question and ReviewFinding.
- Icons Broadcast, Reply and CornerDownRight.

### Changed

- DecisionCard is drawn as Question's rows.

### Fixed

- Parity fixes against the web library.
