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
- **GPUI's `FollowMode::Tail` snaps.** Each layout while following puts the list at its end, so growth shows in one
  frame. The timeline glides instead (`timeline_list::glide`, `timeline_follow.rs`): before the list lays out, while a
  turn runs and the list follows, it calls `pause_following_tail()` and moves the list one spring step with
  `scroll_by`; a `canvas` after the list asks for the next frame only while a way is left. GPUI turns following back
  on by itself once the list rests within 1 px of its end, and the next frame pauses it again, so every existing
  reader of `is_following_tail()` stays right at rest; mid-glide, read `Timeline::following()`. The list rests at
  `max_offset_for_scrollbar() + padding top + bottom` (GPUI's maximum leaves the list's padding out). The new end is
  known only after layout, so a glide that reaches the end while a turn runs stays armed for the next line. It is
  gated on `ThreadView::working()` (starting or mid-turn). The fake agent replays a canned turn before it reads the
  first prompt, so that prompt's reply streams with no turn counted: a check of the glide sends a plain turn first.
- **A dropped pixel top is not a scroll up.** The list's pixel top is the heights above its anchor (row, offset)
  plus the offset, so it drops when a row above lays out shorter, and GPUI clamps it when the rows at the end get
  shorter (a final reply laid out short until its background parse lands, a fold). Reading either as "the user
  scrolled up" stopped the glide with the tail follow paused, short of the end with Scroll to end showing (#154). The
  glide stops only when the anchor moved, the top went up, and the list ended further from its end
  (`Glide::step`). `timeline_turn_end_follow_test.rs` runs real turn ends at every frame timing.
- **Keep the reader through a change above.** GPUI anchors on (row, offset): rows below the anchor never move, but
  when the anchor row itself is one that changes (a fold drawing it empty), everything under it moves. Before such a
  splice, note the last changed row on screen and its distance from the view's top; before the next layout (a
  `canvas` placed before the list: its prepaint runs first) lay out the rows above it with `layout_as_root`, as the
  list does, and `scroll_to` the offset that keeps it there (`timeline_list::keep_reader`).
- **A row that lays out short turns GPUI's tail follow back on.** When a layout finds the rows below the anchor too
  short to fill the view, GPUI moves the anchor up to the end and, seeing the end, follows it again. The final reply
  that merges a turn's streamed rows lays out short until its background parse lands, so a reader who had scrolled up
  in that frame was put back at the end and followed (#165). Before a final message applies,
  `Lists::streamed_readers` notes a reader away from the end by the key of their streamed run's first row and their
  offset below it (`timeline_list::within`); the merged row keeps that key, so `Lists::splice_after` finds it whatever
  the message carries (thinking and text, tool calls) and keeps a `timeline_list::Hold`: each frame the layout
  clamped, the glide pauses the tail follow and puts the reader back, until a layout keeps them, the user moves the
  list, Scroll to end or an ask sends it to the end, or 500 ms pass. GPUI's own fix,
  `set_item_measurement_readiness`, would need each row's parse state in the list's predicate.
- **One big wheel turn stops at the end GPUI last measured**: a row added below the overdraw has no height yet, so
  the clamp falls short of it. A test that scrolls "to the end" turns the wheel in steps until the list follows.
- **A list under a floating overlay** (`floating_stack.rs`, the composer): the overlay is `absolute().bottom_0()` over
  the list's area and a `canvas` in it stores its height per `WindowId` and notifies the thread view on a change
  (one frame late). The list's bottom padding is that height plus the fade above it, and every reader of the list's
  padding (`glide`, `away_since`, `after_layout`'s `pads`) gets the same sum, or the end it glides to sits under the
  overlay. Only the overlay's control column `occlude()`s; the fade and the page beside the column carry no hitbox,
  so the wheel and clicks there reach the rows (GPUI has no pointer-events-none: a plain `div` with a background and
  no listener is the pass-through).
- **A measure that redraws on the next frame** (`window.on_next_frame(.. notify)`, `ask_approval_cut`) is never seen
  by a test that reads right after `run_until_parked`: simulate a frame first, or the test passes on a stale measure
  (the short-edit approval test did, until a fade's redraws ran that frame for it).
- **What floats over a list hides rows but must not pass presses to them**: the page behind the stack takes
  `block_mouse_except_scroll()` (presses stop, the wheel scrolls the list), and absolute overlays of the list (the
  minimap rail) stop at the stack's top (`.bottom(inset)`), or its newest ticks sit hidden under it and still take clicks.
- **A disclosure the user opens keeps its header where they clicked it** (T3's `anchorVisibleContent`, #252). A list
  following its end keeps the end pinned, so the rows that open under a header near the bottom push it (and its
  collapse control) above the view. `Lists::splice_anchored` reads the header's offset from the view's top, splices,
  then sets `Motion::keep` to it and stops the glide; `keep_reader` scrolls there before the next layout, which also
  stops the tail follow. Read the offset **before** the splice: `remeasure_items` drops the rows' bounds, so
  `bounds_for_item` is `None` right after it. The reveal that follows stops at the header's top.
- **"More rows below" on a `list`: ask whether the last item is laid out inside the viewport**
  (`bounds_for_item(last)` against `viewport_bounds()`), not `is_scrolled_to_end()`, which is `None` while any row is
  unmeasured, as a long list's always are. Before the first layout (a zero viewport) say no: guessing yes redraws every
  new view once, which the sidebar spinner tests caught (`edge_fade::list_bottom_fade`, #253). Scroll it in a test with
  wheel events (`ScrollEvent`); `scroll_by` and `scroll_to_reveal_item` over unmeasured rows didn't move it.
- **Rows pinned outside a `list` keep the list's one roving focus** (the sidebar's Settled shelf). Keep one entry
  vector and index space; reset the `list` to the entries before the pinned ones and draw the rest in a plain block
  under it. `splice_focusable` gets only the list's handles (the pinned rows `track_focus` their own), only list
  entries go through `scroll_to_reveal_item` / `bounds_for_item`, and the block repeats the list's `key_context`, or
  its arrow, Return and menu bindings never fire there.
- **Spacing steps are rems, and our rem is the text size** (`WindowRoot` sets it to the theme's 14 px), so `py_2p5`
  is 8.75 px, not 10. A row sized to a pixel target (the sidebar's 64 px thread card) takes `px(..)` for its padding
  and gaps; the first pass with rem steps came out 3 px short of its plan.
- **A group of rows opened inside a `list` goes in one row's capped scroll box**, not back into the list (the turn
  fold, #331): the head row draws the group's rows in a `max_h` + `overflow_y_scroll` div with a `ScrollHandle` kept by
  `window.use_keyed_state` (no view field), and every other row of the group draws empty. The list then sees one row
  change height, so the tail follow and keep-reader logic work as for any row. A running group sticks to its bottom
  by `scroll_to_bottom()` on each draw while its handle is within 1 px of its end. A row that stands in for another
  (the live row, then the finished line in its place) gets the same box height, or the swap moves what's under it.
