# Code and diff rows

Drawing code line by line: the timeline's diffs (`workspace/diff_view.rs`) and anything like them.

- **Rows inside a `max_h` scrolling column get `flex_shrink_0()`.** Flex children shrink by default, so once the
  content passes the max height a wrapped row is squeezed below its text and the next row paints over its last line
  (the approval diff's long line). The scroll box scrolls only if its rows keep their size.
- **A row that wraps can't sit in a `uniform_list`**: it lays every row out at one height, so a long line had to be
  cut at the card's edge (#289). The edit card draws plain wrapped rows and caps how many it builds instead (its
  first `MAX_ROWS`, all of them after Show all), as T3 wraps its diffs by default.
- **Syntax colors for code come from `ui::syntax`**: diff rows line by line (below), markdown code fences through
  `highlight_code` (the whole block, see kit-markdown.md). Parse each side of a diff in order (old: context + removed, new: context + added) so a block
  comment or docstring colors through, keep the spans' highlight *names*, resolve them with
  `theme.highlight_theme.style(name)` per drawn row so a theme switch recolors, and cache the parse per diff
  (`diff_view::prepared`): a frame then builds only the rows it shows.
- A view's `render` holds its entity leased: `cx.entity().read(cx)` inside a render helper panics. Pass `this: &V`
  in (`diff_view::body`), and give a `uniform_list` closure a `cx.weak_entity()` for its clicks.
- `items_center()` centers an icon on the whole text block, so beside text that can wrap or hold newlines (a shell
  row's multi-line command) the icon floats between lines. Use `items_start()`, a set `line_height`, and put each
  icon in a box one line tall (`shell_card.rs`, #261).
