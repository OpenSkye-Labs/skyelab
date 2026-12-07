# Kit: markdown skin

Part of [kit.md](kit.md).

## Markdown skin (`ui/markdown.rs`, `ui/highlight_theme.rs`, `ui/syntax/fence.rs`)

- Import markdown names (`TextView`, `TextViewState`, `RangeHighlight`, `TableData`, `MarkdownNode`, ...) from
  `ui::markdown` only: since 7d-2 they are ours (`ui::markdown::own`), the only drawing. The parity tests that compared ours with
  gpui-base's engine read frozen records of it since 8j-1 ([kit-frozen.md](kit-frozen.md)); 8k removed the crate.
- A reply fades in with `.motion(markdown::stream_fade(live))` (280 ms per word, 10 ms stagger, ease-out).
- Code fences: `ui::syntax::highlight_code` parses the whole block (a block comment colors through) and names scopes
  with the fence table, which matches gpui-component's colors (`markdown_code_test`, a fixture from its 0.11 code).
  Diff rows keep the shorter table in `syntax.rs` until their colors change on purpose.
- The engine ours replaced (gpui-base 0.11) panicked ("is not a char boundary", `inline_flow.rs` `hanging_len`) when a line breaks
  right before an inline code chip that starts with up to two closing marks and a space, a space, or a mark and a tab
  (`` `; ls` ``, `` ` x` ``) and non-ASCII text follows in that paragraph: the hang ends inside the chip's measured
  piece and shifts the next line's offsets by its length. Until 7d-2 the timeline drew such a reply with ours; since
  then ours draws every reply, and `markdown_select_cjk_test` / `markdown_own_table_test` draw, select and copy those
  inputs. Never `catch_unwind` around a draw.
- `ui::HighlightTheme` reads a theme's `highlight.syntax` names; with none, `ui/code_colors.json` (NOTICE.md).

## Markdown model (7c) (`skyelab-core/src/markdown.rs`, `markdown/`)

- `skyelab_core::markdown::Document` is our parse of a reply: blocks, inline runs with marks, the rendered text and
  source map (`rendered()`, `range_for_source`), table data (`Table::data`) and custom blocks (a `BlockParser`, as
  mermaid's). It runs the `markdown` crate under `catch_unwind` (it panics on some input; a panic shows the text as one
  plain paragraph). No GPUI: it is tested without a window.
- It matches gpui-base's parse exactly, its quirks included, so 7d could swap model and
  drawing together without moving a pixel: `workspace/markdown_model_test.rs` and `markdown_model_stream_test.rs`
  compare it with frozen records of the engine's public outputs (rendered text, the source map of every byte, code blocks, table data,
  custom blocks) over `tests/fixtures/markdown/`, whole, chunk by chunk and with several chunks per parse. A new
  corpus file joins both tests by being there; put an input the model gets wrong there first.
- A `TextViewState` that was never drawn parses without its view's extensions (mermaid's block parser), and its
  first draw reparses the whole text: draw a fresh state once before streaming into it in a test, or the stream is
  parsed without the parser and the final read sees a whole parse, not the streamed one.
- The old engine called its code block and table hooks on more than one pass of a draw, so the frozen records keep the
  first of each block (by address or source span), never "the first N".
- `append` reparses only from the last top-level block's start, as the engine does. So a reference whose definition
  arrives in a later block stays literal text while streaming (a pinned quirk; a whole parse links it).
- Left for 7d: drawing, selection, find marks, the stream fade and the background parse of texts over 4 KB (a task
  on the view).

## Markdown drawing (7d-1a) (`ui/markdown/own.rs`, `own/`)

- `ui::markdown::own` draws our model with our elements, under the engine's names (`TextView`, `TextViewState`,
  `RangeHighlight`, `RenderedText`, `CodeBlock`, `MarkdownNode`, `MarkdownParseContext`, `TableData`,
  `stream_fade`), re-exported by `ui::markdown` since 7d-2; it names nothing from another kit.
- 7d-1a draws paragraphs and inline marks, headings, lists and task boxes, quotes, rules, code blocks (our
  highlighter, cached per block content), custom blocks, find marks and the fade; 7d-1b adds the inline flow (below).
  7d-1c-1 adds tables and HTML blocks (below); 7d-2 adds selection and copy and makes ours the only drawing.
- The state is an entity that renders itself (only its own notifies redraw it), counted as `MarkdownOwn` in
  `SKYELAB_DEBUG_RENDERS`. Appends parse in the background from the last top-level block; a replace of 4 KB or less
  parses at once. A parse takes the text there when it starts, so appends queued meanwhile are parsed together.
- Parity tests (`workspace/markdown_draw_test.rs`, `markdown_draw_stream_test.rs`) drew the engine and ours in one
  window and compared quads, underlines and copy buttons (since 8j-1, ours against frozen records of the engine's); a one-character find mark on every character reads where
  each glyph lands (a test window exposes no glyphs). The corpus is all of it, 7c's and the `html-*.md` files, since
  7d-1c-1; a quad's string carries its content mask (clipping counts), and the buttons are "Copy code" and "Copy table".
- A test window sets no text color, so text around a text view is GPUI's default black. With
  `inherit_text_color`, the old engine took that for an inverted surface in a dark theme and recolored code backgrounds
  and links: a harness drawing markdown sets the theme's foreground, as the timeline does.
- The mermaid card renders its diagram on worker threads, which a gpui test scheduler reports as nondeterminism and
  whose frames depend on timing: parity tests draw a stand-in card instead.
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
  plus half its descent each side), rounded at the engine's `radius.sm` (half the theme radius, as the old kit's theme
  bridge set it), in the inline code color, which leaves the text runs so it isn't painted twice. A fading chip fades its box.
- Each piece paints as its own `Text` on one line, at its exact origin (`Text::paint_origin`), with its links, find
  marks and fades sliced to it; link hits read the piece's own offsets.
- Images: a `data:` URL is decoded here (cached per URL; GPUI's loader only fetches), any other URL goes to GPUI's
  loader, as the engine does. An image's size is its own once loaded (one `img` laid out at min size), else a square
  of 0.75 of the line height, narrowed to the wrap in its ratio. A linked image opens on click and middle click.
- `<mark>`: `own::mark_colors` (the `color` attribute, else the style's `background-color`, else yellow; hex or
  black/white/blue/yellow) and black or white text by contrast over the page; a clear mark keeps the text color.
- Shortcuts (named at the spot): the wrapper gets the whole rest of a hard line, not the engine's 256-byte reach; a
  flow keeps its layouts for one frame, not across frames (no cross-frame cache needed: 7d-1c-2, below).
- Tests: `markdown_draw_flow_test` sweeps the flow documents across widths and `inline-breaks.md` at every pixel
  from 120 to 420; a mutation that survives means the corpus lacks that input (`inline-flow.md`, `inline-breaks.md`
  grew that way).

## HTML in the model (7e) (`markdown/html.rs`, `html_space.rs`, `html_bounds.rs`)

- HTML converts as gpui-base converted it, on html5ever (0.40) and its rcdom: an HTML block is `Block::Html { raw,
  children, span }`, `children` the converted blocks (headings, paragraphs, lists, quotes, `pre` code with its
  `language-x` class, tables, images). An element holding blocks is a nested `Html` with an empty `raw` and no span:
  gpui-base nested a root there, and each adds a line to the rendered text. Inline, only an `<img>` converts (an
  image run); other lone tags keep `Inline::html` and add no text, and the text between two inline tags stays
  markdown text (an inline `<script>`'s too: it shows, nothing runs).
- gpui-base cleaned the HTML first: it wrote it back with white space folded by block or inline context, comments
  and the doctype dropped, attribute values trimmed and optional end tags left out, then parses that again. We do
  the same round trip (`html_space::write`), because the reparse moves text an omitted `</p>` or `</li>` lets in.
- Only `href`, `title`, `src`, `alt`, `width`, `height`, `style`, `color` and `class` are read; `script` and
  `style` drop anywhere in an HTML block. gpui-base dropped them only as blocks and showed their source inside inline
  HTML (`<b>`, a cell, a heading): a pinned difference (`scripts_inside_inline_html_drop_where_the_engine_shows_them`).
  A link keeps its decoded `href` for the click check (`opens_in_browser`: http and https only).
- Bounds, pinned in `markdown_html_test.rs` and `html_bounds.rs`'s own test: html5ever's tree builder is quadratic in nesting, so a block with
  more than 2,048 start tags or 32 open formatting elements (counted by one tokenizer pass that never reads raw text, so a `<style>` inside `<svg>` can't hide tags from it, and
  that counts formatting per table cell) never reaches it, and
  one nested deeper than 32 levels isn't converted; such a block shows its text as one paragraph (tags, scripts,
  styles and comments dropped). Inline tag pairs nest at most 32 deep and pair in one pass. A debug build's walk
  takes about 6 KB of stack a level (measured: 40 nested `<div>` overflowed 256 KB): keep the caps if a parse moves
  to a smaller stack than the 512 KB macOS gives secondary threads.
- `markdown_html_parity_test.rs` compares the `html-*.md` corpus with frozen records of gpui-base whole and streamed (files up to 1 KB
  in 1-byte chunks, so every tag is cut at every byte); 7c's parity tests skip those files by name. Converted HTML tables have no span, so the harness
  tells them apart by content, and the corpus must not repeat one.

## Markdown tables and HTML blocks (7d-1c-1) (`own/table.rs`, `own/blocks.rs`)

- A table draws as gpui-base's table did: text at 14/15 of the body; each
  column at least 48 px, else its widest cell line (each line trimmed and shaped in its runs, inline code at 0.875
  with 4 px insets each side; a cell holding an image measured by the inline flow, unwrapped) plus 24 px padding and
  a 1 px divider for all but the last; its floor `min(width, 4 rem)` raised to its widest word (a run without white
  space, each CJK character its own word; #187, as T3's `word-break: normal`: a code link never breaks mid-token);
  both less the divider and rounded up to device pixels. When the floors add up to more than the frame, the frame
  scrolls sideways (`overflow_hidden` then `overflow_x_scroll`, so its clip stays inside the border as before, and
  `restrict_scroll_to_axis`, so a vertical wheel isn't turned sideways and reaches the timeline) over a
  `own-table-content` div as wide as the floors, with `ui::edge_fade` fades in the table's fill over each edge that
  hides columns (#199: without them nothing said the table scrolled; `markdown_table_edge_cue_test`) (`markdown_table_narrow_test`, `markdown_table_scroll_test`). Each row is a flex row of cells (grow 1e6, min and max from the floor and width, `px_3`, `py 7px`, content
  centered or end-aligned for those alignments) and slack (grow by the column's share, placed by its alignment,
  carrying the divider), so narrow columns fit and the widest share the rest. The frame is on `popover` (the
  engine's `surface`) with the border and the theme radius; the header row on `table_head`/`table_head_foreground`,
  rounded inside the frame's 1 px border; body rows hover in `table_hover`; the actions hook sits below with `mt_1`.
- Cell leaves are keyed `(table start, ordinal + 1)` (`blocks::Key`, as the engine's `TextLeafKey`), so find marks
  and the fade reach cells and a streamed row fades alone. Every other leaf is `(block start, 0)`.
- An HTML block draws its `children` as the engine's nested root: each child takes the container's place in the
  flow until it shows a block of its own. HTML children have no source span, so neither engine paints find marks or
  fades in them (find counts matches it doesn't show: fix after 7d-2); their paragraphs' element ids are their
  address in the parse. A table without a span takes its place among its siblings as its id, as the engine's does,
  so two in two HTML blocks share ids on both engines (a pinned quirk until 7d-2).
- Shortcut: columns are measured every frame (the engine caches them on the parsed table); no cross-frame cache
  needed (7d-1c-2, below). A selection that starts in a cell stays in it (7d-2, below).
- Tests: `markdown_draw_table_test` (every table document at twelve widths, hover, a streamed cell's fade),
  `markdown_own_table_test` (the copy menu, an HTML reply's height, a table in a reply the engine can't draw);
  `tables.md` holds the table and HTML-flow inputs the mutations asked for.

## Markdown end-to-end checks (7d-1c-2)

- Our view is a `Role::Document` whose synthetic `TextRun` children carry the rendered text (`TextViewState::a11y_runs`,
  built by the kit's text-input runs with no caret, kept until the text or scale changes), as the engine's
  `TextView`: macOS shows it as a group whose value is the reply text. Built only while an accessibility client is
  attached. An element that replaces an engine element keeps its a11y role and synthetic children too: unit parity of
  quads can't see them, only an agent-desktop tree of a live window does (`own_a11y_test` covers the runs).
- Cross-frame cache: not needed. `scripts/perf.sh stream`, main and ours alternating, best of 4: p50 3.0 / p95 4.2 ms
  on main, 3.0 / 3.9 ms ours; no view renders more than on main. Ours renders `MarkdownOwn` once per reply in view per
  frame its parent draws (240/s at peak over ~4 replies); the engine's element lays out as often, uncounted.
- Live checks with agent-desktop: `snapshot --max-depth` is at most 50 (more is an error envelope, not a short tree),
  a snapshot can fail as "not exposed through accessibility" or time out while another app is unresponsive (retry,
  and check `"ok":true`), and its focus and AX reads redraw the whole window: count render settling before them.

## Markdown selection (7d-2) (`own/select.rs`, `own/copy.rs`, `ui::selection`)

- A reply is one `ui::selection` item: `select::Register` (around the view) clears the frame, lets every `Text` leaf
  and flow piece push its run (`select::Pick`: leaf key, start in the leaf, flow or not), records table cells and
  diagrams (`select::Mark`), then registers the runs with a copy function. A leaf paints its selected range under its
  glyphs with the find-mark row boxes (each row to its text's end, as the engine paints), not the run's box.
- Copy is gpui-base 0.11's plain serializer (`copy.rs`): a reply isn't a scrolling text view, so the engine finds no
  block under the ends (`state.rs` 860) and copies from the first block holding a selection to the last: each block's
  selected text then `\n`, list items one after another, table rows a line (cells by a space) and a blank line after,
  a diagram's text when the band covers it (`selection::covers_block`), blocks it only reached nothing. Cmd-C trims;
  `selection::selected_text` doesn't (the engine's facade keeps the newline too).
- A leaf without a source span (an HTML child) is keyed by its node's address in the parse (`select::leaf_key`): the
  drawing and the copy walk the same `Document`.
- Engine rules ported, each found by the corpus parity test: a gesture whose points never touch a glyph (or a
  newline's half-line slot) selects nothing when it ends; a Shift-click counts the anchor's own press, not the drag
  before it; a double click needs a glyph and on spaces paints them but copies nothing; a triple click on a glyph of
  plain text copies that text as is, anywhere else (an inline flow, past a line's end) it selects the paragraph and
  copies it through the serializer (with its `\n`); a drag or Shift-click after a multi-click extends by its unit; a
  selection that starts in a table cell (the whole cell, padding included) stays in it; a link opens on a click, not
  at the end of a drag.
- Tests: `markdown_select_parity_test` (every corpus file, drags, double and triple clicks, Shift-click, a
  multi-click's drag, a table drag, on both engines: Cmd-C, the facade's text and the highlight boxes),
  `markdown_select_app_test` (in the timeline: across replies, Quote, a dialog clearing it, links, the code copy
  button, auto-scroll), `markdown_select_cjk_test`.
- **A text split across views must keep its gaps.** A document's first block has no top gap and its last no bottom
  gap, so a streamed reply split into rows of whole blocks (`timeline::split_live`) lost 34 px at each cut (the cut
  part's last gap, the heading's top gap after it) and moved everything under it. `TextView::joined(above, below)`
  draws a part's first and last block as they sit inside the whole; test with the sum of the rows' heights across a
  split (`a_streamed_reply_split_into_rows_keeps_its_height`).
- **Unwrapped text that scrolls sideways** (a code block with Wrap lines off, #333): `whitespace_nowrap()` alone
  isn't enough, since a block child stretches to the scroller's width and the scroll max stays 0. Make the scroller a
  `flex()` row and its one child `flex_none().min_w_full()`, so the line's own width is what scrolls; keep the
  header's buttons outside the scroller (they're Tab stops; the a11y audit allows only control-free sideways
  scrollers). The edge fades read the last layout's scroll, so a test draws one more frame before checking them.
