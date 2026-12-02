# GPUI rules: what a modal covers, and macOS's AX gaps

Part of [accessibility.md](accessibility.md); the same rules apply.

- **The focused element goes through the window (macOS).** AppKit answers an app's `AXFocusedUIElement` from its key
  window, and NSWindow names itself, never GPUI's focused node, so `agent-desktop --headed type` timed out on every
  field and the terminal ("did not become focused", #125). `skyelab_ax_sys` gives GPUI's window classes an
  `accessibilityFocusedUIElement` that asks the content view (AccessKit's adapter) first, as it does for hit tests.
  Check it with an AX client while the app is frontmost: an inactive app has no focused element at all. Round 7 read
  focus while another app was in front and saw the window and `focused = false` (#125). **And launch it as users do
  (`open`, Finder): GPUI makes AccessKit's adapter after the window is shown, and the adapter learns that its view
  has the focus only from a key change, so a window already key as it opens answered with itself until it lost key
  and got it back (#197).** A bare binary started from a shell opens its window inactive, which hid this from every
  check after #125; `skyelab_ax_sys` now replays GPUI's `windowDidBecomeKey:` once for a window key when patched, and
  `skyelab-ax-sys`'s `ax_focus` test opens a real window that is key from the start and asks NSApp for its focus. An
  inactive Cocoa app still names its first responder (with AXFocused false) where ours names the window; closing that
  gap needs AccessKit's tree state, so it is left as is. To check: `agent-desktop focus-window --app skyelab` (or
  `osascript -e 'tell application "System Events" to set frontmost of process "skyelab" to true'`), click the
  terminal or the composer, then `agent-desktop is focused @<ref>` and, for the app,
  `osascript -e 'tell application "System Events" to get {role, name} of (value of attribute "AXFocusedUIElement" of process "skyelab")'`.

- **A modal's focus lands on a control the tree names (#185).** The tools sheet focused its panel's own
  `FocusHandle`, a container `div` with no role, so GPUI's test said the keys were in the panel while Accessibility
  saw no focused element, and the first Tab went to a button scrolled out of view. Focus the sheet's shown tab
  (`DockArea::focus_shown_tab`, drawn by the next frame), or give a container that keeps the keys on purpose (the
  "Open a surface" panel's letter keys) a role and a name. Don't use `window.focus_next()` for "the first control":
  it walks the whole window's tab order and left the sheet for the rail. Tests check the focused node's role and
  name inside the sheet, not `contains_focused`.

- **A modal is a `modal_trap`, so no key reaches what it covers (#230).** `FocusTrapExt::modal_trap` (with
  `on_land` when its first stop isn't the right landing) registers the layer with the kit's key guard; dialogs need
  nothing. A text field inside the layer keeps typing, paste and IME composition (`modal_key_guard_test`). IME and
  dictation insert text without a key event, so the guard can't see them: never leave the focus under a modal.

- **Something that takes the keys on its own never fires under another modal (#200).** Narrowing the window floats
  the tools panel as a sheet, which focuses its tab; with Settings open, that focus-out closed Settings, and under a
  dialog it took the dialog's keys. `fit_right_dock` holds the sheet back (`RightFit::held`) while Settings or a
  dialog is open, and `Workspace::render` refits once neither is. Test such a path with the modal open and the window
  active: GPUI reports focus-out only in the active window.

- **What a modal covers leaves the tree.** GPUI answers an AXPress on any node it built, so Send behind an open
  Settings still pressed (#125). Wrap covered content in `ui::a11y_hidden(id, covered, child)`: one hidden node
  whose subtree AccessKit drops (no node at all while not covered). The window root hides its content under a dialog,
  the dialog layer every dialog but the top one, and the workspace everything beside the rail under Settings (and
  Settings under a dialog). A deferred child (menu, dialog, Settings) is drawn under the window's root, never under
  the wrapper it was opened from, so each overlay that can be covered wraps itself. Tests read it as
  `ElementSnapshot::hidden()`.
- **Disclosure and AXShowMenu on macOS come from `skyelab_ax_sys::patch_nodes`.** accesskit_macos 0.26 has neither,
  so the window root patches AccessKit's node class once a client attaches: a row whose description starts
  `folder, expanded` / `folder, collapsed` (`ui::tree_item`) gets AXDisclosing (setting it presses the row), a file row
  none; an element whose `accessibility_id` starts with `ui::MENU_ID_PREFIX` lists AXShowMenu and gets a right press
  at the centre of its part on screen (#194) (with the right button number: AppKit's made-up mouse events say button 0, which GPUI reads as left).
  agent-desktop still lists Expand/Collapse on every tree item; on a file row they do nothing. Checked live (round 7,
  with an AXUIElement probe): a file row's AXActionNames are only AXShowMenu, AXPick and AXPress, and its attribute
  names have no AXDisclosing (a folder's do). `AXUIElementIsAttributeSettable(AXDisclosing)` still says yes on a file
  row, because AppKit answers it from the class-wide setter; an `accessibilityIsAttributeSettable:` override on
  AccessKit's class didn't change that answer, so it wasn't kept. So the Expand/Collapse that agent-desktop shows
  come from the row's role (AXOutlineRow) or that settable answer, not from an action we list.
