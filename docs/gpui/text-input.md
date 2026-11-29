# Text input

SkyeLab's own text editing (own UI kit, stage 6), and the gpui-component text field lessons the composer still
depends on until 6c-2.

## Ours (`ui/text_input*.rs`, `ui/text_edit.rs`, `ui/text_field.rs`)

- A one-line field is a `ui::TextInput` entity (`TextInput::new(window, cx).placeholder(..)`) drawn by
  `ui::TextField` (`.bare()` / `.bare_large()` inside a chrome of its own). Never import gpui-component's `InputState`
  or `Input`: `kit_boundaries_test` fails on it. A text area is the same entity with `.auto_grow(min, max)`
  (`ui/text_area*.rs`); `Textarea` / `TextareaState` stay only in the composer (until 6c-2, which moves it onto our
  tokens), the code editor is 6d.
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
  both sets are tested on any host). A binding that should reach a field names that context; `Input` is
  gpui-component's text areas. A test that presses editing keys calls `ui::bind_keys`.
- Enter emits `PressEnter` and propagates; Escape only ends a composition and propagates; Backspace and Left at the
  start, Right at the end and Copy with nothing selected propagate (the window's text selection copies then).
- A surface that closes on `on_mouse_down_out` and can hold a field skips presses for which `ui::on_field_menu`
  is true: the field's right-click menu hangs outside it (`popover.rs`, `details_panel.rs`, `composer_picker.rs`).
- A press on a control inside the field (the ×) calls `window.prevent_default()` on mouse-down, or GPUI focuses
  whatever focusable holds the field.
- A composition's marked steps emit no `Change`; its commit, unmark or Escape emits one when the text differs from
  before it began, so lists never filter on half-typed Pinyin. `set_value` emits no `Change` and clears undo. `Blur` is what Settings and the tab rename save on, so the field's own
  right-click menu taking the focus is not a blur (`blur_held`).
- A mouse-down handler that moves the focus (opening a menu) calls `window.prevent_default()`: GPUI focuses the
  pressed `track_focus` element after the handler and would take it back.
- The input is a view of its own and never notifies from layout or paint; a blink notifies only it.
- A drag listens on the window (`window.on_mouse_event` in paint), so it goes on outside the field.
- A selection is filled as a path: a quad antialiases fractional edges differently from gpui-component's text areas.
- Inline tokens (the composer's chips, `ui/text_tokens.rs`, `text_area_tokens.rs`): a `Token` covers bytes of the
  text equal to its own text, so the value stays plain text. Build them with `TextContent::with_token` and install
  them with `set_content` (no history) or `set_tokens` (text, selection and undo kept; refused mid-composition, through
  the selection, on other text, or in a single-line field). `set_value` drops them. A selection grows to whole
  tokens; an edit that cuts into one takes it whole; each undo step keeps the tokens its edit took and puts them back.
  `TextField::token(..)` draws each one inside gpui-base's box (one line high, the row's width at most); it is
  measured in `request_layout`, wraps as one unit, and the text selection stops at its edges. A press on one selects
  it. A field without tokens calls no renderer.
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

## gpui-component's text fields (the composer until 6c-2, the code editor until 6d)

- `Textarea::on_paste` sees the `ClipboardItem` before the text goes in; returning `true` keeps it out (long pastes
  become attachments that way).
- Our `ui::TextInput` has inline tokens of its own (above); until 6c-2 the composer still uses gpui-base's:
- Something inline in a text field that must act as one unit (the composer's mention chips) is a gpui-base inline token:
  `InputContent::with_token` over the text's own bytes, `set_tokens` / `set_value(content)`, drawn by
  `Textarea::token(..)`. The engine already steps the caret over it, expands edits to the whole token, keeps it in
  undo, copies its text and refuses to change tokens mid IME composition, so no overlay or custom text element.
  `set_value` drops the tokens and emits no `Change`: re-mark them after it (`ThreadView::set_prompt`), and move a
  field's text with `content()`, not `value()` (`composer_mentions.rs`).
- gpui-component's `Textarea` / `Input` element writes its own `disabled` and `readonly` builder values into the state
  on every render, so `state.set_readonly(true)` is undone by the next frame. Drive read-only from the element
  (`.readonly(dictating)` in `composer.rs`). Programmatic `set_value` / `insert` still edit a read-only field.
