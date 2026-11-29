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
  on the view).

## Markdown drawing (7d-1a) (`ui/markdown/own.rs`, `own/`)

- `ui::markdown::own` draws our model with our elements, under the engine's names (`TextView`, `TextViewState`,
  `RangeHighlight`, `RenderedText`, `CodeBlock`, `MarkdownNode`, `MarkdownParseContext`, `TableData`,
  `stream_fade`), so 7d-2 swaps by re-export. The timeline uses it only when a debug build has
  `SKYELAB_VERIFY_MARKDOWN=own` (`own::set_on` in tests); it names nothing from gpui-base or gpui-component.
- 7d-1a draws paragraphs and inline marks, headings, lists and task boxes, quotes, rules, code blocks (our
  highlighter, cached per block content), custom blocks, find marks and the fade. The engine draws a paragraph with
  inline code or an image through its own inline flow layout (padded code chips at 0.875 size, its own line
  breaking): ours draws those plainly until 7d-1b; tables draw as plain rows until 7d-1c; `<mark>` colors, selection
  and copy wait too (7d-1b, 7d-2). The model converts HTML since 7e (below), but the drawing draws nothing for a
  `Block::Html` yet (its `children` wait for 7d-1b/c), so the `html-*.md` files stay out of its corpus; 7d-2 makes
  ours the only engine.
- The state is an entity that renders itself (only its own notifies redraw it), counted as `MarkdownOwn` in
  `SKYELAB_DEBUG_RENDERS`. Appends parse in the background from the last top-level block; a replace of 4 KB or less
  parses at once. A parse takes the text there when it starts, so appends queued meanwhile are parsed together.
- Parity tests (`workspace/markdown_draw_test.rs`, `markdown_draw_stream_test.rs`) draw the engine and ours in one
  window and compare quads, underlines and copy buttons; a one-character find mark on every character reads where
  each glyph lands (a test window exposes no glyphs). The corpus is 7c's, less the documents 7d-1a can't draw yet,
  named in `SKIPPED`; a later stage shrinks that list.
- A test window sets no text color, so text around a text view is GPUI's default black. With
  `inherit_text_color`, the engine takes that for an inverted surface in a dark theme and recolors code backgrounds
  and links: a harness drawing markdown sets the theme's foreground, as the timeline does.
- The mermaid card renders its diagram on worker threads, which a gpui test scheduler reports as nondeterminism and
  whose frames depend on timing: parity tests hand both engines the same stand-in card.
- In a test, turn a view's fade on and draw once before the text grows: both engines read the motion when an append
  lands, so text appended before the first draw with it doesn't fade.
- Markdown fixtures: a list can interrupt a paragraph only when it starts at 1, so a nested list starting elsewhere
  needs a blank line before it.

## HTML in the model (7e) (`markdown/html.rs`, `html_space.rs`, `html_bounds.rs`)

- HTML converts as gpui-base converts it, on html5ever (0.40) and its rcdom: an HTML block is `Block::Html { raw,
  children, span }`, `children` the converted blocks (headings, paragraphs, lists, quotes, `pre` code with its
  `language-x` class, tables, images). An element holding blocks is a nested `Html` with an empty `raw` and no span:
  gpui-base nests a root there, and each adds a line to the rendered text. Inline, only an `<img>` converts (an
  image run); other lone tags keep `Inline::html` and add no text, and the text between two inline tags stays
  markdown text (an inline `<script>`'s too: it shows, nothing runs).
- gpui-base cleans the HTML first: it writes it back with white space folded by block or inline context, comments
  and the doctype dropped, attribute values trimmed and optional end tags left out, then parses that again. We do
  the same round trip (`html_space::write`), because the reparse moves text an omitted `</p>` or `</li>` lets in.
- Only `href`, `title`, `src`, `alt`, `width`, `height`, `style`, `color` and `class` are read; `script` and
  `style` drop anywhere in an HTML block. gpui-base drops them only as blocks and shows their source inside inline
  HTML (`<b>`, a cell, a heading): a pinned difference (`scripts_inside_inline_html_drop_where_the_engine_shows_them`).
  A link keeps its decoded `href` for the click check (`opens_in_browser`: http and https only).
- Bounds, pinned in `markdown_html_test.rs` and `html_bounds.rs`'s own test: html5ever's tree builder is quadratic in nesting, so a block with
  more than 2,048 start tags or 32 open formatting elements (counted by one tokenizer pass that never reads raw text, so a `<style>` inside `<svg>` can't hide tags from it, and
  that counts formatting per table cell) never reaches it, and
  one nested deeper than 32 levels isn't converted; such a block shows its text as one paragraph (tags, scripts,
  styles and comments dropped). Inline tag pairs nest at most 32 deep and pair in one pass. A debug build's walk
  takes about 6 KB of stack a level (measured: 40 nested `<div>` overflowed 256 KB): keep the caps if a parse moves
  to a smaller stack than the 512 KB macOS gives secondary threads.
- `markdown_html_parity_test.rs` compares the `html-*.md` corpus with gpui-base whole and streamed (files up to 1 KB
  in 1-byte chunks, so every tag is cut at every byte); 7c's parity tests skip those files by name. Converted HTML tables have no span, so the harness
  tells them apart by content, and the corpus must not repeat one.
