# Kit: text selection

Part of [kit.md](kit.md).

## `ui/selection.rs`, `ui/selection/`

- One selection per window: `selection::new_state` (kept by `WindowRoot`), `Layer` (drawn first: starts each frame,
  takes left presses), `SelectableText`, `DialogTexts` (the dialog layer draws dialogs in it, so while one is open a
  selection lives only among dialog texts), and `KeepSelection`. `band.rs` holds gpui-base 0.11's band, word and line
  rules with no window; `selection_parity_test` runs a behavior table against frozen records of gpui-base's `SelectableText` at 14 px.
- A press goes to ours on our text, and in blank space while ours holds text this frame.
- Items of many runs with a copy function (`selection::register`, markdown since 7d-2), keyed items
  (`selection::register_keyed` with a `Keyed` resolver and copy, `keys_of`, `select_keys`; the diff viewer since
  8g-2, `state/keyed.rs`) and drag auto-scroll are built. `diff_viewer_parity_test` runs the viewer's gestures against
  frozen records of its old gpui-base engine. Not built: `reveal_range`, highlights and a custom colour
  (no caller), `clear_with` (the viewer never used it); touch handles and the edit menu.
- Text inside a scroller moves without its item (#339: a code block with Wrap lines off scrolls sideways). An end
  stores a `Pin` (its run's index and length, and its place from the run's layout origin), so it follows its
  characters (an end off every run, as a press in the block's padding, pins to the nearest run on its row that shows
  there); an end on a run whose length changed reads from the item's origin as before. Keyed
  items never pin (their rows are virtualized). Each `Run` keeps `window.content_mask()` from its prepaint as `clip`:
  a double or triple click outside it selects nothing, since GPUI lays out (and `index_for_position` finds) the
  glyphs a scroller hides. A drag still counts hidden text as touched: a drag held past the timeline's top relies on it.
