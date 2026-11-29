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

## Markdown drawing (7d-1a) (`ui/markdown/own.rs`, `own/`)

- `ui::markdown::own` draws our model with our elements, under the engine's names (`TextView`, `TextViewState`,
  `RangeHighlight`, `RenderedText`, `CodeBlock`, `MarkdownNode`, `MarkdownParseContext`, `TableData`,
  `stream_fade`), so 7d-2 swaps by re-export. The timeline uses it only when a debug build has
  `SKYELAB_VERIFY_MARKDOWN=own` (`own::set_on` in tests); it names nothing from gpui-base or gpui-component.
- 7d-1a draws paragraphs and inline marks, headings, lists and task boxes, quotes, rules, code blocks (our
  highlighter, cached per block content), custom blocks, find marks and the fade; 7d-1b adds the inline flow (below).
  Tables draw as plain rows until 7d-1c; selection and copy wait for 7d-2. HTML blocks and inline HTML show no text in our model until 7e converts them
  (`html-blocks.md` stays out of the corpus), and 7d-2 makes ours the only engine.
- The state is an entity that renders itself (only its own notifies redraw it), counted as `MarkdownOwn` in
  `SKYELAB_DEBUG_RENDERS`. Appends parse in the background from the last top-level block; a replace of 4 KB or less
  parses at once. A parse takes the text there when it starts, so appends queued meanwhile are parsed together.
- Parity tests (`workspace/markdown_draw_test.rs`, `markdown_draw_stream_test.rs`) draw the engine and ours in one
  window and compare quads, underlines and copy buttons; a one-character find mark on every character reads where
  each glyph lands (a test window exposes no glyphs). The corpus is 7c's, less the documents 7d-1a can't draw yet,
  named in `SKIPPED` (after 7d-1b: the five with a table); a later stage shrinks that list.
- A test window sets no text color, so text around a text view is GPUI's default black. With
  `inherit_text_color`, the engine takes that for an inverted surface in a dark theme and recolors code backgrounds
  and links: a harness drawing markdown sets the theme's foreground, as the timeline does.
- The mermaid card renders its diagram on worker threads, which a gpui test scheduler reports as nondeterminism and
  whose frames depend on timing: parity tests hand both engines the same stand-in card.
- In a test, turn a view's fade on and draw once before the text grows: both engines read the motion when an append
  lands, so text appended before the first draw with it doesn't fade.
- Markdown fixtures: a list can interrupt a paragraph only when it starts at 1, so a nested list starting elsewhere
  needs a blank line before it.


## Markdown inline flow (7d-1b) (`own/flow.rs`, `flow_layout.rs`, `wrap.rs`, `image.rs`)

- A paragraph with inline code, an image among text, or two or more images draws as the engine's inline flow; one
  image alone is an `img` in its own box, and text alone stays one `Text` (7d-1a). The rule is the engine's
  (`paragraph.rs`), so a paragraph never switches layout between the engines.
- The flow is one element with a measured layout: hard lines at `\n`; GPUI's line wrapper over the text, each inline
  code run entering as a measured piece (word by word, then grapheme by grapheme, when wider than the line); a line
  wider than the wrap once shaped is wrapped again with a smaller budget; a rest that fits stays whole; up to two
  closing marks and the spaces after a chip hang on its line. Each piece is shaped in its own size (inline code at
  0.875 of the text around it, with 4 px insets), a body strut sets the line's baseline, text pieces get equal leading
  and images sit centered on the body line.
- A chip's box is centered on its capital height with the descender room shared above and below (0.125 of its size
  plus half its descent each side), rounded at the engine's `radius.sm` (gpui-component's bridge: half the theme
  radius), in the inline code color, which leaves the text runs so it isn't painted twice. A fading chip fades its box.
- Each piece paints as its own `Text` on one line, at its exact origin (`Text::paint_origin`), with its links, find
  marks and fades sliced to it; link hits read the piece's own offsets.
- Images: a `data:` URL is decoded here (cached per URL; GPUI's loader only fetches), any other URL goes to GPUI's
  loader, as the engine does. An image's size is its own once loaded (one `img` laid out at min size), else a square
  of 0.75 of the line height, narrowed to the wrap in its ratio. A linked image opens on click and middle click.
- `<mark>`: `own::mark_colors` (the `color` attribute, else the style's `background-color`, else yellow; hex or
  black/white/blue/yellow) and black or white text by contrast over the page; a clear mark keeps the text color.
- Shortcuts (named at the spot): the wrapper gets the whole rest of a hard line, not the engine's 256-byte reach; a
  flow keeps its layouts for one frame, not across frames (7d-1c's perf run decides).
- Tests: `markdown_draw_flow_test` sweeps the flow documents across widths and `inline-breaks.md` at every pixel
  from 120 to 420; a mutation that survives means the corpus lacks that input (`inline-flow.md`, `inline-breaks.md`
  grew that way).
