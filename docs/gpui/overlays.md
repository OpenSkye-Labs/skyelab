# Menus and hover overlays

Rules for popups and hover-only controls, each with the bug that taught it.

- **A `dropdown_menu`/`Popover` inside a `list()` row never paints its menu**: its open state flips (the
  `on_open_change` callback fires) but nothing draws. Own the `PopupMenu` in the list's view and draw it there with
  `deferred(anchored().position(..))`, closing on its `DismissEvent` (the sidebar's snooze menu, `Sidebar::open_snooze`).
  The same goes for `context_menu` (right-click): it opens and takes the focus but paints nothing. Open the menu from
  the row's right mouse-down instead (`Sidebar::open_row_menu`).
- **`.invisible()` still records `debug_selector` bounds but registers no mouse handlers**: a hover-only overlay
  (`group_hover(.., visible)`) takes no `simulate_click` in tests even though `debug_bounds` finds its button. Test
  what the click does by calling it directly, and check the click itself in the running app.
- **A popover's search field holds the focus after the popover is gone** unless closing hands it back: record where
  the focus goes (the composer's prompt, not whatever had it, since a click on the trigger button may own it) and
  restore it in a `cx.defer` only while the hidden field is still focused (`composer_picker_keys::close_picker`).
- **Reset a list highlight on the field's `TextInputEvent::Change`, not on `cx.observe`**: a `TextInput` notifies on
  focus and on every caret blink, so an observer resets the highlight all the time.
- **"Is the pointer really on me" comes from a hitbox, not bounds.** Bounds read true through a sheet painted over the
  element; `hitbox.is_hovered_at(pos, window)` says no. An element whose div already occludes can still get its own
  answer from a child `canvas` that inserts a `HitboxBehavior::Normal` hitbox at prepaint: a child's hitbox sits over
  its parent's (`ui/dock/handle.rs`).
- **A tooltip is checked against the frame before.** `Window::draw` decides whether a shown tooltip stays
  (`prepaint_tooltip`) before it updates the hit test, so after a resize's last frame a tooltip whose element moved
  away stays drawn until the mouse moves (#175). The workspace's bounds observer asks for one more frame
  from inside a next-frame callback, since those run before that tick's own draw. Not reproduced live: `SKYELAB_VERIFY_ACTIONS`'
  `hover:` leaves the real cursor outside the window, and a resize then hides the tooltip on both builds; it needs the
  real cursor resting on the element.
- **A kit dialog over Settings** (Providers' Add provider account): the dialog layer is the top modal, so keys and the
  focus go to it, and Esc closes only it. On close it gives the focus back to what was focused when it opened, and a
  mouse press doesn't focus a kit `Button`: an opener the mouse can reach focuses a known control first (Providers
  focuses its **+** when the focus isn't in Settings), or the focus is lost. Its `on_close` defers any update of the
  view that opened it, since that view may be what closed it (a re-entrant update panics).
  Settings closes when the focus leaves it while the window is active, and the dialog takes the focus, so its
  focus-out lets its own dialog through (`add_step()` set); other dialogs (the palette) still close it. A test of
  this activates the window and lets Settings hold the focus for a frame before opening the dialog: opened in the
  same update, there is no focus-out, and the test passed while the live app closed Settings (2026-12-06).
- Actions that show only on hover or keyboard focus (a message's copy / time / fork row, T3's `group-hover` plus
  `focus-within`): `.group(name)` on the message, and on the actions wrapper `.opacity(0.)`,
  `.group_hover(name, |s| s.opacity(1.))`, then `.track_focus(&handle)` and full opacity while
  `handle.contains_focused(window, cx)`, so a Tab onto a button inside shows the row. Not `.in_focus`: despite its
  name it applies while the element is *inside* a focused one (`within_focused`), never when a child has the focus
  (gpui-pre 0.3.14; #346's review). The focus change redraws the window, so the check is fresh. Keep the handle per
  row (`window.use_keyed_state((.., key), ..)`), and fade with opacity, never `invisible()`: a hidden div skips paint,
  so its buttons drop out of the accessibility tree and agent-desktop can't press them without hovering
  (`timeline_menu::actions`, #332). A test of the reveal reads `<selector>-focused` after `window.refresh()`: an
  element holds one `debug_selector` (a caller's call replaces the helper's), and a cached view reused by a plain
  `window.draw` records no selectors.

## A late read belongs to the menu that asked

A read that fills an open menu (the composer's `#` pull requests) is stored on that menu (`Menu::_prs`), not
detached and matched later by kind and offset: a menu closed and reopened at the same offset matches too, and the
old read's rows land in it. Stored, the read drops with its menu. The gh process may still finish (a dropped task
stops at its next await, and in tests the background work can already have run), but its result goes nowhere.
