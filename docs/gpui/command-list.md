# Command list (`ui/command_list.rs`)

- `ui::CommandList::new(&state)` is built each frame by its owner, which keeps a `ui::CommandListState` entity. Rows
  come in `CommandGroup`s (an optional heading) or flat `items`; each `CommandItem` is named by its label and drawn by
  its `child`. The owner ranks the rows; the list never filters.
- The owner owns the query field and puts it in `header` (the palette's large one) or `search(&field)` (the file
  picker's, gpui-component's medium `Input` with a search icon), so the list's `SkyeCommandList` keys (Up, Down, Enter)
  reach it: the field's own bindings propagate, and GPUI then tries the next binding for the key.
- When the query changes, call `select_first()` (it picks from the rows drawn next): a redraw keeps the highlight on
  an item that still exists, so nothing else puts it back on the best row. Escape is the dialog's (`ui::DismissDialog`); capture it to go back.
- Rows sit in GPUI's `list` with `ListSizingBehavior::Infer` and `max_h` on the list itself (the measured height is
  capped there, and its padding works as scroll padding).
- `ListState` traps: an unmeasured row counts as 0 px in `scroll_to_reveal_item`, so Up from the first of 200 rows
  revealed nothing until `.measure_all()`; new rows go in with `reset` (which measures again; `splice` doesn't), the
  scroll top moved by as many rows as the highlight moved, then a reveal one draw later, once measured.
  `bounds_for_item` and the scrollbar's content size both leave out the list's padding (`PaddedList` adds it, or the
  wheel stops short of the end). Test long lists (over the 1000 px overdraw), not 30 rows.
- One pick per gesture and per shown set of rows: a click with `click_count() > 1` picks nothing, Enter picks on
  its key-down only when it isn't an auto-repeat (`Confirm` notes the row and lets the key go on, because an action
  can't see `is_held`), and after a pick nothing more picks until other rows are shown. A double-click on Add
  project's "Add <folder>" once bound the folder on the account page the first click opened.
- Hover highlights without scrolling (revealing a clipped edge row under a resting pointer would loop); keys
  reveal the highlighted row. `on_confirm` runs deferred, after the key press or click.
- Still theirs inside it: the `Input`
  (stage 6) with its search glyph (`SkyeIcon::SearchField`, kept only for that field's look; use `Search` elsewhere). Never import gpui-component's `command` module or `IndexPath`: `kit_boundaries_test` fails on it.
