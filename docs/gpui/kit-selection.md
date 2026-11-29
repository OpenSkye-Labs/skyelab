# Kit: text selection

Part of [kit.md](kit.md).

## `ui/selection.rs`, `ui/selection/`

- One selection per window: `selection::new_state` (kept by `WindowRoot`), `Layer` (drawn first: starts each frame,
  takes left presses), `SelectableText`, `DialogTexts` (the dialog layer draws dialogs in it, so while one is open a
  selection lives only among dialog texts), and `KeepSelection`. `band.rs` holds gpui-base 0.11's band, word and line
  rules with no window; `selection_parity_test` runs a behavior table against gpui-base's `SelectableText` at 14 px.
- A press goes to ours on our text, to gpui-base's on its text (`TextSelection::is_selectable_at`), and in blank space
  to ours while ours holds text. Known limit until 8g-2: with app text on both engines, a drag from blank space in the
  diff viewer selects timeline text.
- Items of many runs with a copy function (`selection::register`, markdown since 7d-2) and drag auto-scroll are
  built. Not built: `reveal_range`, highlights and a custom colour (no caller); virtualized-row keys, `copy_with` /
  `clear_with` (8g-2); touch handles, the edit menu and gpui-component dialog scopes (8j).
