# GPUI rules: virtualized lists

Part of [docs/gpui.md](../gpui.md).

- **Selecting text across virtualized rows** (`ui::selection`, 8g-2): the whole list is one keyed item, registered
  each frame by an element around it (`diff_viewer_select.rs`, `selection::register_keyed`) with the rows drawn now
  as its runs. Its `Keyed::resolve` turns a window point into a content key (line, byte) from those rows, and each
  end keeps the key it resolved to when it was set, so the selection outlives rows that scroll away; `Keyed::copy`
  reads from the keys over every row. The item paints nothing: draw `selection::keys_of` as highlights yourself, and
  test them with `window.painted_quads()`. A press in the list takes the focus through its own `track_focus`, so its
  Copy runs; the window root's copy **trims** the text, so code (a first line's indent) needs its own copy action in
  the view's key context.
- **`list` forgets every row height at a new width**, hints from `with_uniform_item_height` too, its first layout
  included; the wheel and the scrollbar then stop at the last row measured. Give the hint again after the list's
  prepaint whenever its width changed, and test with one big wheel event, also after `simulate_resize`.
- A test reading `window.painted_quads()`: quads come in drawing order (`order` is the layer, often equal), and a
  border is four quads of the full bounds masked to its edges, so check `content_mask` too. Their bounds are in
  device pixels (`(scaled)`, 2x in a test window): divide by `window.scale_factor()` before using one as a mouse point.
- `.hover(..)` paints from the element's own hitbox, not its id: rows that share an id still hover one at a time (a
  mutation giving every table row one id changed no pixel), so unique ids there are for element state, not hover.
- **Scrolling up over rows the list never measured skips them.** `scroll_by` turns pixels into rows by the heights
  it holds, and rows above the view carry only the one-row hint until laid out (after End, a scrollbar jump, a
  resize). Move up at most the list's overdraw per frame (`diff_viewer_select.rs`, `UP_STEP`), for Page Up and for
  a big upward wheel turn alike; downward is safe, as those rows were just drawn.
- **A drag that leaves a list ends on another participant** (text behind a dialog shares its scope), and the window's copy then takes that text. Keep the drag's last end over your
  own text and copy from it in your own copy action.
- In tests, `Hitbox::is_hovered` follows the last mouse move, not a simulated scroll event's position: check a
  wheel handler's position against the hitbox bounds.
- `UniformListScrollHandle::scroll_to_item` only records the request: the list applies it when it next draws. A
  test (or code reading the offset right after) must get the list drawn first (`cx.notify()` on its view, then
  `run_until_parked`), or the offset is still the old one (`files/tree_view_test.rs`).
