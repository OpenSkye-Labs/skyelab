# GPUI rules: text selection

Part of [docs/gpui.md](../gpui.md).

- App code reads and changes the window's one text selection through `ui::selection` (`clear`, `selected_text`,
  `suppress`, `.keep_selection(id)`), never gpui-base's names (`kit_boundaries_test`, row `8g selection`). Plain
  selectable text is `ui::selection::SelectableText`. Agent replies (markdown) register with `ui::selection` since
  7d-2 (`selection::register`, one item of many runs with a copy function; kit-markdown.md). Until 8g-2 these still
  use gpui-base's selection, so the facade acts on both: `diff_viewer.rs`, `diff_viewer_select.rs`, the facade's own
  gpui-base calls in `ui/selection.rs`, and the test fixtures `dialog_test.rs`, `selection_rig.rs`,
  `diff_viewer_drag_out_test.rs`, `selection_parity_test.rs`, `selection_their_suppress_test.rs`. With a reply on
  screen, a drag from the diff viewer's blank space selects timeline text (known limit until 8g-2). There is no
  event for a pointer selection changing. To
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
- Drag auto-scroll (`selection/scroll.rs`, gpui-base's rule): a drag held near or past an edge that clips selectable
  text (an item whose bounds pass its hitbox's `content_mask`) wheels the container under the pointer every 16 ms,
  12 to 64 px by distance, and stops after three ticks in which the anchor's text didn't move. A move with no button
  (it came up outside the window) stops the loop, so the next drag can start it again.
- An item lives while its element keeps a marker in its element state (`selection::drawn_marker`): GPUI carries
  element state through frames that reuse a cached view's prepaint (the timeline is a `cached_view`, and a composer
  redraw reuses it, so `prepaint` doesn't run and nothing re-registers) and drops it once the element isn't drawn.
  A selection whose end's text departs clears, as gpui-base's `endpoint_departed` does: a keyboard thread switch,
  or a long timeline scrolling the anchor's reply away (virtualized rows aren't drawn), leaves nothing to copy from
  text that is gone. Never keep text only because it was drawn once: it may belong to another thread.
- In a test window a drag selection doesn't survive its list scrolling the anchor's row away (that rule), so a
  test of auto-scroll starts in a row that stays in view, with the top row cut off by the edge first.
- GPUI's `TextLayout::index_for_position` finds no row for a point exactly on the line between two rows (`Err(0)`):
  a hit test there probes a hair lower, as gpui-base's row boxes give it the lower row.

