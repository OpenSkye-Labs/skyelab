# Kit: text selection

Part of [kit.md](kit.md).

## `ui/selection.rs`, `ui/selection/`

- One selection per window: `selection::new_state` (kept by `WindowRoot`), `Layer` (drawn first: starts each frame,
  takes left presses), `SelectableText`, `DialogTexts` (the dialog layer draws dialogs in it, so while one is open a
  selection lives only among dialog texts), and `KeepSelection`. `band.rs` holds gpui-base 0.11's band, word and line
  rules with no window; `selection_parity_test` runs a behavior table against gpui-base's `SelectableText` at 14 px.
- A press goes to ours on our text, and in blank space while ours holds text this frame. gpui-base's selection is
  no longer driven (8g-2).
- Items of many runs with a copy function (`selection::register`, markdown since 7d-2), keyed items
  (`selection::register_keyed` with a `Keyed` resolver and copy, `keys_of`, `select_keys`; the diff viewer since
  8g-2, `state/keyed.rs`) and drag auto-scroll are built. `diff_viewer_parity_test` runs the viewer's gestures against
  its gpui-base reference (`DiffViewer::reference_engine`). Not built: `reveal_range`, highlights and a custom colour
  (no caller), `clear_with` (the viewer never used it); touch handles, the edit menu and gpui-component dialog scopes
  (8j).
