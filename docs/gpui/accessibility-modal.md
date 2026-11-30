# GPUI rules: what a modal covers, and macOS's AX gaps

Part of [accessibility.md](accessibility.md); the same rules apply.

- **The focused element goes through the window (macOS).** AppKit answers an app's `AXFocusedUIElement` from its key
  window, and NSWindow names itself, never GPUI's focused node, so `agent-desktop --headed type` timed out on every
  field and the terminal ("did not become focused", #125). `skyelab_ax_sys` gives GPUI's window classes an
  `accessibilityFocusedUIElement` that asks the content view (AccessKit's adapter) first, as it does for hit tests.
  Check it with an AX client while the app is frontmost: an inactive app has no focused element at all.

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
  at its centre (with the right button number: AppKit's made-up mouse events say button 0, which GPUI reads as left).
  agent-desktop still lists Expand/Collapse on every tree item by role; on a file row they now fail undelivered.
