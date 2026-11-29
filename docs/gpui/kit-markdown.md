# Kit: markdown skin

Part of [kit.md](kit.md).

## Markdown skin (`ui/markdown.rs`, `ui/highlight_theme.rs`, `ui/syntax/fence.rs`)

- Import markdown names (`TextView`, `TextViewState`, `RangeHighlight`, `TableData`, `MarkdownNode`, ...) from
  `ui::markdown` only. It is the one file that names gpui-base's engine, so stages 7c/7d swap the parser and the
  drawing behind the same names. `kit_boundaries_test` fails on the `text` and `highlighter` modules of
  gpui-component and on gpui-base's markdown names anywhere else.
- `markdown::install` builds gpui-base's `TextViewDefaults` from our theme (colors, radius, table head and hover,
  inline code on `accent`, code blocks on `muted`, text following its container's color) with our code highlighter.
  gpui-component installs its own on every `Theme::change`, so `themes::show` calls ours right after the bridge.
- Installing the defaults (a global) redraws nothing: `themes::show` refreshes the windows after it, and a test notifies
  its view before reading the next frame, or it reads the old one.
- A reply fades in with `.motion(markdown::stream_fade(live))` (280 ms per word, 10 ms stagger, ease-out).
- Code fences: `ui::syntax::highlight_code` parses the whole block (a block comment colors through) and names scopes
  with the fence table, which matches gpui-component's colors (`markdown_code_test`, a fixture from its own code).
  Diff rows keep the shorter table in `syntax.rs` until their colors change on purpose.
- `ui::HighlightTheme` reads a theme's `highlight.syntax` names; with none, `ui/code_colors.json` (NOTICE.md). The
  bridge passes the same JSON to gpui-component's input (the file preview).
