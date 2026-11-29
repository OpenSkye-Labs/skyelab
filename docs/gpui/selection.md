# GPUI rules: text selection

Part of [docs/gpui.md](../gpui.md).

- App code reads and changes the window's one text selection through `ui::selection` (`clear`, `selected_text`,
  `suppress`, `.keep_selection(id)`), never gpui-base's names (`kit_boundaries_test`, row `8g selection`). Plain
  selectable text is `ui::selection::SelectableText`. Until 8g-2 / 7d-2, markdown (`TextView`) and the diff viewer
  still join gpui-base's selection; the facade acts on both. There is no event for a pointer selection changing. To
  act on a selection (Quote), listen for the mouse-up on the container with `capture_any_mouse_up` and read
  `selection::selected_text` in `cx.defer_in`: by then the drag has ended, and a click on your button has already run.
- A button that acts on the selection gets `.keep_selection(id)` (`KeepSelection`), or pressing it clears the
  selection first. A control's mouse-down calls `selection::suppress` so its press starts no selection (`ui::Button`
  and `ui::TextInput` do). Float it with `deferred(anchored().position(window_point))`: the mouse event's position is
  already in window coordinates. `simulate_mouse_down/move/up` over a `TextView` makes a real selection in tests.
- Two window-wide mouse engines side by side (ours and gpui-base's selection): GPUI runs capture listeners in paint
  order and bubble listeners in reverse, and gpui-component's `Root` paints its `TextSelectionLayer` before our
  `WindowRoot`, so our bubble listener runs before theirs. gpui-base starts a selection from any press, snapping to
  its nearest text: a press ours takes must call `GlobalState::suppress_text_selection` (and clear theirs) in our
  bubble listener, or a drag from our text across theirs selects in both (`selection_cross_drag_test`).
- Cmd-C reaches a selection's copy only along the focused element's dispatch path, and with nothing focused keys
  reach only the window's outermost node. `WindowRoot` puts its `SkyeSelection` key context on its root div (an
  ancestor of every focused node) and tracks the selection's focus on a zero-size child; a press that starts ours
  focuses that only when nothing in the window has the focus, so a focused page keeps its own key bindings.
- Never `track_focus` an element that covers the whole window: GPUI adds a focus-on-click listener to it, and every
  press no focusable child takes (blank space, a label) then moves the focus there and blurs the focused field.
- Bind Copy as `cmd-c` on macOS and `ctrl-c` elsewhere, never both: key bindings run before a view's key-down, and
  ctrl-c on macOS is a focused terminal's interrupt (`selection_ctrl_c_review_test`).
