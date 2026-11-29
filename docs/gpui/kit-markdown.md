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

## Markdown model (7c) (`skyelab-core/src/markdown.rs`, `markdown/`)

- `skyelab_core::markdown::Document` is our parse of a reply: blocks, inline runs with marks, the rendered text and
  source map (`rendered()`, `range_for_source`), table data (`Table::data`) and custom blocks (a `BlockParser`, as
  mermaid's). It runs the `markdown` crate under `catch_unwind` (it panics on some input; a panic shows the text as one
  plain paragraph). No GPUI: it is tested without a window.
- Nothing draws from it yet. It matches gpui-base's parse exactly, its quirks included, so 7d can swap model and
  drawing together without moving a pixel: `workspace/markdown_model_test.rs` and `markdown_model_stream_test.rs`
  compare it with the engine's public outputs (rendered text, the source map of every byte, code blocks, table data,
  custom blocks) over `tests/fixtures/markdown/`, whole, chunk by chunk and with several chunks per parse. A new
  corpus file joins both tests by being there; put an input the model gets wrong there first.
- A `TextViewState` that was never drawn parses without its view's extensions (mermaid's block parser), and its
  first draw reparses the whole text: draw a fresh state once before streaming into it in a test, or the stream is
  parsed without the parser and the final read sees a whole parse, not the streamed one.
- The engine calls its code block and table hooks on more than one pass of a draw: a test collecting them keeps the
  first of each block (by address or source span), never "the first N".
- `append` reparses only from the last top-level block's start, as the engine does. So a reference whose definition
  arrives in a later block stays literal text while streaming (a pinned quirk; a whole parse links it).
- Left for 7d: drawing, selection, find marks, the stream fade and the background parse of texts over 4 KB (a task
  on the view). For 7e: HTML blocks and inline HTML other than `<br>` and the `b/i/u/s/mark` pairs stay raw
  (`Block::Html`, `Inline::html`), with no text, until their conversion lands.
