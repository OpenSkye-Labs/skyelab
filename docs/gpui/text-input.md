# Text input

SkyeLab's own text editing (own UI kit, stage 6). It replaced gpui-component's inputs; "theirs" below means
gpui-component / gpui-base 0.11, which the frozen records of the old parity tests still hold ([kit-frozen.md](kit-frozen.md)).

## Ours (`ui/text_input*.rs`, `ui/text_edit.rs`, `ui/text_field.rs`)

- A one-line field is a `ui::TextInput` entity (`TextInput::new(window, cx).placeholder(..)`) drawn by
  `ui::TextField` (`.bare()` / `.bare_large()` inside a chrome of its own). A text area is the same entity with `.auto_grow(min, max)`
  (`ui/text_area*.rs`); the composer's prompt is one too (`.bare()`, inline tokens); a code editor is the same entity
  with `.code_editor()`, drawn by `ui::CodeEditor` (below); the file preview draws one (6d-2c).
- A text area wraps where gpui-base's did (`text_wrap.rs`: UAX #14 opportunities at grapheme ends, measured widths,
  continuation rows indented by the leading spaces) and shapes each row alone, so its pixels match theirs; GPUI's
  own `shape_text` wraps elsewhere. Its height is a measured layout (rows at the given width, between min and max),
  so it never notifies from layout to grow. A content-sized pass (`MinContent` / `MaxContent`, no known width) measures at
  no limit but returns width 0: the width it returns is its flex basis, and an unbounded one pushed the commit
  message over its sparkle button (`text_area_flex_test.rs`). Up/Down keep an x (`goal_x`); a caret at a soft wrap keeps `line_end`
  to stay on the earlier row. Home/End are the paragraph's; Cmd-Up/Down (Ctrl-Home/End) the text's.
- Enter in a text area adds a line (`PressEnter` emitted, not propagated); Cmd/Ctrl-Enter, or a plain Enter with
  `submit_on_enter`, adds nothing, propagates and drops that keystroke's platform text (`swallow_newline`), so no
  ancestor no-op is needed. Enter during a composition commits it and submits nothing. A pasted `\r\n` or `\r`
  becomes `\n` (theirs kept `\r`); a typed line break ends the undo step's typing run, as theirs did.
- The input method's `bounds_for_range` for a range across rows is on the start's row, at least 1 px wide, as
  theirs: a test comparing the two moves ours to the text's origin, since theirs answers from the bounds it is given.
- `text_edit::Buffer` holds the text, selection, composition and undo with no GPUI types; test editing rules there.
  Every insert, typed, pasted or from the input method, goes through `text_edit::fit` on one line (line breaks and
  tabs dropped) or `fit_lines` in a text area (both kept, `\r` as `\n`), 64 KiB at most. `bounds_for_range` answers from the last frame even right after an edit: the input method asks
  before the next frame, and `None` puts its window at the screen's corner.
- Keys are actions in the `SkyeTextInput` context (`text_input_keys::bindings(mac)`; the platform is a parameter so
  both sets are tested on any host). A binding that should reach a field names that context. A test that presses editing keys calls `ui::bind_keys`.
- Enter emits `PressEnter`; it propagates except a text area's plain or Shift-Enter that adds a line; Escape only ends a composition and propagates; Backspace and Left at the
  start, Right at the end and Copy with nothing selected propagate (the window's text selection copies then).
- A surface that closes on `on_mouse_down_out` and can hold a field skips presses for which `ui::on_field_menu`
  is true: the field's right-click menu hangs outside it (`popover.rs`, `details_panel.rs`, `composer_picker.rs`).
- A press on a control inside the field (the ×) calls `window.prevent_default()` on mouse-down, or GPUI focuses
  whatever focusable holds the field.
- A composition's marked steps emit no `Change`; its commit, unmark or Escape emits one when the text differs from
  before it began, so lists never filter on half-typed Pinyin. `set_value` emits no `Change` and clears undo, so a button enabled by a field's text (Commit, Add) reads the value
  in render and redraws on `Change` only when emptiness flips (`ChangesView::new`), not on every keystroke. `Blur` is what Settings and the tab rename save on, so the field's own
  right-click menu taking the focus is not a blur (`blur_held`).
- A mouse-down handler that moves the focus (opening a menu) calls `window.prevent_default()`: GPUI focuses the
  pressed `track_focus` element after the handler and would take it back.
- The input is a view of its own and never notifies from layout or paint; a blink notifies only it.
- A drag listens on the window (`window.on_mouse_event` in paint), so it goes on outside the field.
- A selection is filled as a path: a quad antialiases fractional edges differently from the gpui-component text areas ours were matched to.
- Inline tokens (the composer's chips, `ui/text_tokens.rs`, `text_area_tokens.rs`): a `Token` covers bytes of the
  text equal to its own text, so the value stays plain text. Build them with `TextContent::with_token` and install
  them with `set_content` (no history) or `set_tokens` (text, selection and undo kept; refused mid-composition, through
  the selection, on other text, or in a single-line field). `set_value` drops them. A selection grows to whole
  tokens; an edit that cuts into one takes it whole; each undo step keeps the tokens its edit took and puts them back.
  `TextField::token(..)` draws each one inside the box gpui-base drew (one line high, the row's width at most); it is
  measured in `request_layout`, wraps as one unit, and the text selection stops at its edges. A press on one selects
  it. A field without tokens calls no renderer.
- A token's element is a real element: give it an id, a role, a name and `.on_click` and it gets its own
  accessibility node (a child of the field's) and its click, after the field's press has selected it (the composer's
  context chips, #325). Wrap it in `.test_support()` too, or the test tree (`ui::test_support::tree`) never lists it.
  The renderer runs during the field's layout, outside the owning view's update, so it may read that view.
- Inserting into a field from code with no `Window` (a task's `update`, another view's event): `cx.defer` the edit and
  run it through the view's `AnyWindowHandle` then. Inside an update that holds the window, `handle.update` fails, so
  never call it directly there (`composer_inline.rs`'s `later`).
- `TextField::read_only(true)` refuses the user's, the platform's and accessibility edits (no `SetValue`), keeps the
  caret, selection and copy, and still emits `PressEnter` for Enter and Cmd/Ctrl-Enter. It is read from the builder
  every frame; `set_value`, `set_content`, `replace` and `insert` (the program's edits) still apply, uncapped.
- `TextField::on_paste(..)` sees each paste first, from the keys and the menu (which then offers Paste for any
  clipboard, an image too); returning `true` keeps it out. It isn't asked while read-only or disabled.
  It runs as a `capture_action` on the field's element, before the input's own `Paste` listener: a `cx.listener`
  runs inside the entity's update, so a hook called from there panics if it reads or edits the field (a hook that
  puts the text in itself, `replace`, must be able to).
- An input's focus hooks belong to the window it was made in: `TextInput::rebind(window, cx)` makes them again in
  another (after the old one closed, too), keeping the text, tokens, selection and undo history.
- A custom element can draw child elements of its own (a text area's chips): measure each with
  `layout_as_root(MaxContent, ..)` in `request_layout`, then lay it out again, `prepaint_at` its place in `prepaint`
  (keep it in the prepaint state) and `paint` it in `paint` (`text_area_tokens.rs`). Its drawn bounds snap to device
  pixels while text positions don't, so a test comparing the two allows half a pixel.

- Multi-line `set_value` leaves the caret at the end; gpui-base's left it at 0..0. Code that relied on theirs sets
  the caret itself (`ThreadView::set_prompt` puts it at the start, so Up walks prompt history).
- A field's chip step lives in the kit: `TextInput::merge_tokens(found, cx)` keeps the held tokens and adds the found
  ones the selection isn't inside (the composer's mentions and the Gallery's sample both call it).

## The code editor (`ui/code_editor.rs`, `code_element.rs`, `code_paint.rs`, `code_layout.rs`, `code_syntax.rs`, `code_keys.rs`, `code_pairs.rs`, `code_fold.rs`, `code_gutter.rs`, `code_cursors.rs`, `code_edits.rs`, `text_cursors.rs`, `text_undo.rs`)

- It matches gpui-component's code editor as the file preview built it (`code_editor_*_test.rs`, now against frozen
  records): 8 px above
  and below, 6 left, 10 right, at least three digits of line numbers, a 6 px gap and an 18 px fold lane, rows 1.5 times
  the mono size, tabs to the next 2-column stop counted from each row's start. Keep it like for like: before changing
  a behavior, read theirs (gpui-base 0.11's `input/` source); several odd ones are kept on purpose (Down after End goes to the next
  row's start; a row off the view is reached by column, not x; a read-only editor lets Enter through).
- It builds only the rows in view and a page above and below. Anything that needs a row outside them (the input
  method's box, a click, a key) asks `Lines::holds` first; Up, Down and Page keys always land inside the page around
  the caret. The line map (`code_layout`) follows the buffer's changes (`Buffer::changes_since`) and wraps again only
  the lines they touched; a frame compares `Buffer::version`, never a copy of the text.
- Text keeps its line breaks as typed: CRLF stays CRLF (a saved file changes only where it was edited), `\n` ends a
  line and a `\r` before it is part of the break. Inserts are capped at 2 MiB (the preview's file cap), not 64 KiB.
- The wheel scrolls by the editor's own row height (its last frame's `line_height`): `window.line_height()` there is
  the window's text style, 23 px against the code's 19.5.
- Past the last line there is room to scroll, half the text box without its padding and at least three rows, as
  gpui-base's `empty_bottom_height`: a file's end can come up to the middle. A trackpad (pixel deltas) past either end
  stretches the text and springs it back with `ui::overscroll`, the port lists use; the scroll itself stays held and
  only `Lines::scroll_y` moves by the stretch, so paint and hit tests follow it. Line deltas (a wheel) and reduce
  motion only scroll; text with room to scroll keeps the event even at an end, as theirs.
- Select All keeps a backward selection backward (the caret at the start), as gpui-base's `set_selection`; text
  fields and areas select forward. Kept different on purpose: after an input method commit theirs' Down takes the
  column from the layout while text was still marked (two columns past after `let 你`); ours from the caret.
- Its paint matched the file preview's gpui-component editor pixel for pixel (6d-2c, `alleo-native-window diff
  --tolerance 0` of main against the swap): the gutter is filled as gpui-component's `input_background()` was (the
  input color at 30% in dark themes, the background in light ones); indent guides are one `PathBuilder::stroke(px(1.))`
  path; guides, matches and selections are clipped to the text right of the gutter (a path's antialiased edge would
  bleed a device pixel into it); only rows in view are painted (built rows above would show in the top padding); a
  selected line break is one space wide (a text area's is a quarter row); chevrons are drawn as gpui-component's ghost
  `Button` was (14 px, a 0.75 rem icon, `secondary_active` while folded, the accent while hovered); and scopes map to
  highlight names by gpui-component's syntect table (`ui::syntax::highlight_editor`, the markdown fences' table, so an
  `impl`'s name stays plain); diff rows keep their own shorter table (`ui::syntax::highlight`), on purpose. A hover inside a
  custom element asks a `Hitbox` (`is_hovered`), never `window.mouse_position()` against its own boxes: a key press
  hides hover until the pointer moves, and an overlay blocks it, as gpui-component's buttons behaved.
- No caret line fill, on purpose (6d-2c): `editor.active_line.background` is not read. The file preview never drew
  one on main, because gpui-component's parsed theme dropped the highlight's `editor.*` colors. A fill could come back
  later as a deliberate, visible change.
- The file preview focuses the editor when it opens a file at a line and after Discard, as gpui-component's
  `set_cursor_position` did; Discard puts the caret back at its line and character column (held to the line's end).
- Colors: up to 64 KiB the whole text is parsed on each change; above it the colors move with each edit until a
  background parse 150 ms after the last one, as gpui-component's syntect highlighter did.
- Language rules (`code_pairs`): plain text (`text`, `plain`, `plaintext`) has no brackets or pairs, JSON pairs
  `{} [] ""` and splits only `{}` `[]`, Python also opens a level after `:` and drops one before a closer, every other
  name gets `() [] {} "" ''`. An opener pairs only before whitespace, the end or `;:.,=}])>`; a quote not after a word
  character or `\`. As gpui-component did here without tree-sitter, strings and comments are never told apart (pairs
  are typed inside them too); keep it that way unless the app adds a real parser.
- Folds (`code_fold`, `code_gutter`): brace blocks two or more lines apart, made with the colors (only for a language
  syntect knows); kept in bytes so edits move them like the colors, and an edit on a fold's lines drops it. Hidden
  lines take no rows in the line map (`LineMap::set_hidden`); Left, Right, Backspace and Delete step out of a fold
  (`prev_char` / `next_char`), and anything asking where a hidden line is drawn gets `None`. The chevrons are
  `div`s laid out with `prepaint_as_root` inside the element so their hit box and accessibility button (`Fold line N`,
  expanded) come in the same frame; their nodes sit under the text input's node. The `ui::test_support`
  snapshots list only elements wrapped in `.test_support()`, so a node a test can't find may only be unwrapped.
- After a fold shrinks the text, ours keeps the scroll inside it; theirs keeps a stale offset until the next scroll.
  Parity tests that fold must not depend on the scroll (a tall enough box), and a sweep of presses must stay on rows
  wholly inside the box: a press on a row cut by the edge scrolls it into view and every later press lands elsewhere.
- **Tests that measure text need real fonts.** `#[gpui::test]` lays text out with GPUI's no-op text system, where every
  character is equally wide, so summed widths always equal shaping there. Build the context with
  `TestAppContext::build_with_text_system(.., Arc::new(gpui_apple::AppleTextSystem::new()))` (macOS; the macOS
  platform itself can't be made off the main thread), as `code_editor_real_text_test.rs` does. `bounds_for_range`
  (the harness's `bounds_of`) takes UTF-16 offsets: convert a byte offset first, or a non-ASCII text reads the wrong
  place. GPUI caches shaped lines, so shaping the same text twice costs nothing: a slowdown probe must change what is
  shaped or how often lines are measured.
- **Timing in tests is unfair to our code by default:** dependencies build at `opt-level = 2` in dev and
  tests (`[profile.dev.package."*"]`), our crate at 0. Hot loops over a whole file go through `std` or `memchr`
  (optimized), not a byte loop of ours; compare in alternating runs, best of five.
- Extra cursors (`code_cursors`, `text_cursors`): the buffer's own selection is the primary, `Buffer::extras` the
  rest. Every single-selection change (`select`, `move_to`, an edit at one range, a new value) drops the extras, so text
  fields, text areas and the composer never see them. A move or select runs once per selection through
  `TextInput::over_all`, each standing in as the primary with its own column (line-end affinity is the primary's
  alone), then `text_cursors::merge` joins overlapping and touching ones by gpui-base's rule (the primary swapped
  back to the front, not rotated). Adding a cursor (keys, Alt-click) and Shift-click don't merge, as theirs.
- Edits with extra cursors (`code_edits`) build one edit per selection against the text as it is and hand them to
  `Buffer::replace_ranges`: applied from the last down, one change-log entry per part (folds, the line map and colors
  follow each), one undo step. An undo step (`text_undo::Step`) is a list of parts stored at their places in the
  text *after* the step, so undo runs them last to first and redo first to last with no offset fixing. Each step
  keeps every selection before and after; a cursor whose edit changed nothing ends a typing or delete run, as theirs. Pairs,
  skip-over, pair delete and the `{|}` split are single-cursor only, as gpui-component's were; with carets only, Cut
  does nothing (theirs' `is_copyable`). Each cursor inserts at most `MAX_CODE_INSERT / n` bytes (an indent is not
  capped). Named limit: an edit with more parts than `MAX_CHANGES` drops the folds and rebuilds the line map.
- gpui-component exposed only its primary selection, so `code_editor_cursors.rs` recorded both editors by one reading:
  the primary, the painted 1 px carets shorter than a row (our indent guides are 1 px quads too), Copy, and the text
  after a marker is typed at every cursor in a fresh replay; theirs left add-cursor and Shift-click states
  unmerged, so the sets were compared only where the reading pins one down.

## Changing a field's text from outside

- A text input's text changes need a `Window` (`set_value`, `reload_value` tell the platform's accessibility and input
  method), and callbacks such as `folder_watch::watch` get only a `Context`. Keep the view's `AnyWindowHandle` from
  the last call that had a window and run the change through `cx.update_window(handle, ..)` (the file preview's
  follow-the-disk reload does). Check the "no unsaved edits" condition again inside that update: the read that
  preceded it ran off the UI thread, and a key typed meanwhile turns a reload into a conflict.
- `set_value` sends the caret to the end and the view to the top. To swap in a file's new text without moving the
  reader (the file changed on disk), use `TextInput::reload_value`: it keeps the caret's line and column, held to the
  new text, and the scroll.
- **Opening a place for the reader (a link's `file:line`) is `jump_to_line`, not `set_cursor_line`** (#251).
  `set_cursor_line` reveals the caret the nearest way, so a line below the view landed on the bottom edge, half cut.
  `jump_to_line` puts it a third of the way down (`Code::jump`, applied at prepaint after the caret's own reveal) and
  highlights it for `LINE_FLASH`, cleared by a task on the executor clock so tests end it with `advance_clock`.

**An Enter that propagates reaches an ancestor's binding after the field's own handling.** Cmd/Ctrl-Enter, a one-line
field's Enter and a text area's plain Enter with `submit_on_enter` call `cx.propagate()` once they have dealt with IME
composition and the platform's trailing newline (`swallow_newline`), so the same keystroke bound to an app action in an
ancestor's context (the composer's `SendAlternate` on `ComposerPrompt`) runs next. Bind those there instead of acting
on `TextInputEvent::PressEnter`, which Settings → Keybindings can't list, and don't also act on the event, or the key
sends twice (#328). A text area's plain or Shift-Enter that adds a line doesn't propagate: act on `PressEnter` for it.
