# Changelog

## Unreleased

### Fixed

- `horizon-a2ui`, against horizon-ui's renderer: Row, Column and List gap 12 (the web's `gap ?? 3`, was 8), a Row
  centres its children by default, List is a plain (horizontal: wrapping) flexbox, Icon draws in `fg`, ChoicePicker
  chips are ToggleButtons, DateTimeInput's glyph trails in sans text, Tabs keeps a (empty) panel per inactive tab.
- PermissionPrompt keeps the description's gap when it has none, as the web's empty `div` does, and its command's `$`
  takes its exact advance.
- Question's option labels take their exact advance (the star and description no longer sit up to 1px right).
- `CodeText` (code blocks, editor, diff and review rows) puts glyphs on Chromium's baseline (`web_baseline_shift`)
  and draws line-throughs where Blink does.
- Inline code is 12px mono with 4px pads in 12, 13 and 14px prose (Markdown and ReviewFinding/thread `InlineText`):
  a second scaled font, "JetBrains Mono Inline 13", and a 4px pad glyph in both scaled fonts.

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
