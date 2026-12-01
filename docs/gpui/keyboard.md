# GPUI rules: Keyboard and focus

Part of [docs/gpui.md](../gpui.md); the same rules apply.

- Commands are `actions!(skyelab, [NewThread, ..])`, bound with `KeyBinding::new("cmd-n", NewThread, Some("Workspace"))`. `KeyBinding::new` panics on `secondary-` (it has no OS to resolve it): use `KeyBinding::load(.., cx)` for those.
  Use `secondary-` (cmd on mac, ctrl elsewhere) for cross-platform bindings.
- A button's `on_click` runs its action with `crate::workspace::dispatch`, never `window.dispatch_action`. The latter
  starts from the focused element, and when that element isn't drawn any more (a menu or popover that just closed)
  GPUI falls back to the window's root node (`WindowRoot`), above the Workspace, so no Workspace handler
  runs and the click does nothing. `dispatch` starts from the focus only while it sits under this window's
  Workspace (`FocusHandle::contains_focused`), else from the Workspace's own handle (`FocusHandle::dispatch_action`),
  deferred like the original. Keys keep going through key contexts. Test a button with a real mouse click
  (`simulate_click`) after focusing a terminal and after focusing an undrawn handle (`click_focus_test.rs`); a
  keyboard press on a button fires on key-up, not key-down. Only the palette and `SKYELAB_VERIFY_ACTIONS` dispatch from
  the focus on purpose (they act like keys).
- Handlers: `.key_context("Workspace").on_action(cx.listener(Self::new_thread))`. Every user command is an action,
  so it is bindable and shows in the command palette. No ad-hoc `on_key_down` for commands.
- The palette lists the actions the focused element can handle (`is_action_available`), so an action that only makes
  sense in some states is registered only then (`ThreadView::handoff_actions`: a Claude thread registers
  `ContinueInCodex` and not `ContinueInClaude`). A handler that is always registered and does nothing shows a dead entry.
- A helper that registers listeners from `render` takes `&Context<Self>` (`cx.listener` needs only `&`): a `&mut cx`
  inside a builder `.map` conflicts with the `cx.theme()` borrow the rest of the element still holds.
- A user keymap is Zed's reload: snapshot `cx.key_bindings()` once every `init` has bound (`KeyBinding` is `Clone`,
  and the snapshot keeps the kit's bindings too), then on each load `clear_key_bindings`, the snapshot, the
  user's rules last. Later wins at equal context depth, so the rules override. A binding added after the snapshot is
  gone at the first reload (⌘Q was), so every `bind_keys` runs before `keymap::init` (`main.rs`'s `init_keys`).
- `NoAction` only hides bindings whose `meta` is not smaller than its own, and a binding without a meta counts as 0
  (the strongest). Give defaults a larger meta than the user's rules, or a user `none` hides nothing.
- When several bindings match a key, GPUI dispatches them in precedence order until one is handled, so a broad
  `Workspace` binding (Esc → composer) is a fallback a deeper context's handler still beats, and a handler can
  `cx.propagate()` to pass the key on.
- A ring drawn inside a dock panel's view (the composer) only changes when that view is notified: panels are cached,
  so whoever moves the ring notifies the view too. A ring over a dock is drawn by the workspace over the `DockArea`
  from `dock_size`, with no bounds bookkeeping.
- `TextInput::set_value` emits no `Change`. A test of a search field types into it
  (`simulate_input`), and the field must be drawn (its section shown) to take the keys.
- Focusable views hold a `FocusHandle` (`cx.focus_handle()`), render `.track_focus(&self.focus)` and implement `Focusable`.
- A modal drawn in the workspace's tree (not a `ui::open_dialog` dialog) wraps its root in `ui::FocusTrapExt`'s
  `.focus_trap(id, &focus)`, or Tab walks past its last control into the window behind it (Settings did). The trap
  passes the wrapped element's role and label to GPUI under the trap's id; `WindowRoot`'s Tab picks the innermost
  drawn trap holding the focus and walks one cycle of the tab order at most (`focus_trap_test.rs`).
- Tab and Shift-Tab are `WindowRoot`'s (`skyelab_root::{Tab, TabPrev}` in its `SkyeRoot` context, bound by
  `ui::bind_keys`). With nothing focused GPUI dispatches from the window's root node, above every key context, so a
  keystroke hook on the root runs a Tab no binding took, in its own window only (`window_root_keys_test.rs`).
- A modal that closes on focus-out must not give the focus back on that path: whatever took it (the palette, F6)
  keeps it. Restore the saved focus only when the focus is still inside the modal or nowhere (Esc, ×, backdrop).
- A binding meant for one of our text fields names its context `… > SkyeTextInput`:
  a binding in a context the focused field doesn't set never fires, and nothing reports it. Scope it to a context only
  its owner sets (`ComposerMenu`, `ComposerPrompt`, `ComposerDictation` on the composer's prompt wrapper), so a search
  field elsewhere in the same view doesn't get it (`composer_keys_context_test.rs`).
- Our read-only `ui::TextInput` still reports Enter and ⌘↩ (`PressEnter`), and a submitting Enter never types a line,
  so the composer needs no dictation-only Send binding and no Enter no-op on its card. It ignores a plain Enter while
  dictating itself (`prompt_subscription`). Update `set_submit_on_enter` on every Change: the composer's send
  shortcut depends on the text.
- A popup the workspace draws (even through `deferred`) still has the Workspace on its key dispatch path, and key
  bindings run before any element's `on_key_down`. So the workspace's `escape` → `FocusComposer` takes Escape before an
  open menu's own handler sees it, whenever a composer is on screen. Close such a popup from the bound action
  (`focus_composer` closes the machine menu, as it closes the details card) and test Escape with a thread open, not
  only over the Welcome page.
- The palette lists an action only when a handler sits on the focused element's dispatch path
  (`Window::is_action_available_in` reads the rendered dispatch tree, not App-level `cx.on_action`). A new palette
  action goes on the workspace (`render.rs`), and its test reads `palette_entries` from a real workspace
  (`palette_gallery_test.rs`), never only `all_action_names`.
  A view's own actions (a thread's Stop) vanish from the palette while focus sits elsewhere (a terminal tab): when the
  palette should still offer them for the view on screen, add entries that call that view directly when they aren't
  already listed (`palette_items.rs` `shown_thread_entries`), and test with focus outside the view.
- Moving focus to something that just appeared (a docked question): do it from `render` once per item, remembering its
  id (`ComposerState::dock_focused`), never on every render, or a click elsewhere is taken back the next frame.
  `window.focus` while drawing is safe: `refresh` is a no-op mid-draw. Don't steal it from a text field holding text.
- `window.focus` sets `window.focused()` at once, not at the next frame, so when several views may take the focus in
  one draw (side chat panes on a Compare page each getting a question), "only while nothing is focused" lets the first
  one win and keeps the rest from stealing it back (`focus_new_question`).
- To override an ancestor's key action (the dialog's Escape, on a palette page that should go back), wrap your view in
  a div with `.capture_action::<ui::DismissDialog>` and `cx.stop_propagation()`: capture runs root-down before the
  bubble handler (`palette_view.rs`).
- A view whose keys live in a key context must `track_focus` on that element. A mouse-down on anything unfocusable in
  it focuses the nearest tracked ancestor; without one inside the context that is the dialog, and the view's keys and
  captures go dead after one click (`ui/command_list.rs`).
- A dock panel that wraps another view (a side chat around a `ThreadView`) must return that view's focus handle from
  `Focusable`: F6 and the dock focus a panel by that handle, and a handle of the wrapper's own leaves the inner
  view's key context (`Thread`) off the dispatch path, so mod+F, Esc and the rest do nothing (`side_chat.rs`).
- A press on a dock tab focuses the tab (`ui::TabList`'s tab focuses itself on mouse-down), and `select_tab`
  moves focus into the panel only when the tab changes: a click on the tab already shown left mod+F and Esc dead.
  Our skin's tab click focuses the panel itself (`ui/dock/tabs.rs`), and the tab bar wrapper in `center_skin.rs`
  focuses the group's shown panel on mouse-up when no panel of the group holds focus. Its toolbar occludes, so a menu opened there keeps its focus. Test a tab click with `debug_bounds("dock-tab-N")`
  (the right dock draws last, so its tabs own those selectors).
- A text field's Esc is its `text_input_keys::Escape` action, which propagates when the field has nothing to close. A
  parent's `on_action(Escape)` (the Preview leaving edit mode) then also gets the Esc pressed in a child input such as
  a find bar, before that bar's own outer-context binding: check for the child (find bar open) and `cx.propagate()`
  (`workspace/files/preview_edit.rs`).
- To ask before a dock tab closes, return `closable() == false` while it must not close (the tab hides its ×) and
  handle `ui::dock::ClosePanel` (the tab menu's Close) on the panel: ask, then dispatch `ClosePanel` again once it may
  close. There is no close-request hook in the dock.
- A test window built with `ui::window_root` after `ui::bind_keys` (`test_support::setup`) walks the stops on a
  simulated `tab`; one without either moves no focus on it: step the tab stops with `window.focus_next` /
  `focus_prev` there (as `toggle_keys_test` and `tab_list_test` do).
- **Tab shows what it focuses (#190).** On the frame a keyboard move (Tab, Shift-Tab, arrows) focuses a kit control,
  it reports where it was drawn (`ui::focus_scroll`) and `ui::a11y_scroll::reveal_focused` scrolls its area after the
  frame, as a browser does; a mouse focus never scrolls. The window root records each frame's focus to tell a change
  (any focus change, mouse ones too), so only windows built with `ui::window_root` reveal: thread tests opened with
  `open_thread` (no root) see no Tab at all, use `open_thread_with(&f, true, cx)`. Areas: `.a11y_scroll_area()` scrolls
  by one wheel event; a `list` wrapper's `.a11y_list_area(&state)` scrolls through the `ListState`, never a wheel (the
  timeline reads a wheel as the user scrolling away, #154); its `_inset` form leaves out what floats over its edges
  (the timeline's top fade and composer). A reveal in a timeline that follows its end stops following and the Scroll
  to end pill shows; a control already in view moves nothing. Settings' body keeps its own reveal with row padding
  (`BodyScroll`); the new one stands aside there. A dock strip scrolls the focused tab in (`dock/tabs.rs`). A kit
  control in a row scrolled wholly out of a list loses its focus (its handle lives in element state), so GPUI's
  made-up spot for an off-screen focused row never reaches a reveal. **Undrawn rows have no tab stops**: a GPUI
  `list` paints only the rows in view (its overdraw is measured, not painted), and tab stops are registered at paint.
  So while a reply streams in taller than the view, with no controls yet, Shift-Tab from the composer passed the
  whole timeline (#190). `timeline_entry` notices a Shift-Tab that leaves the composer stack past the rows while
  rows sit above the view, scrolls the list up just far enough for the row above to draw, puts the focus back and
  runs Shift-Tab again (up to four rows, one a frame); the reveal then shows the control it lands on. In a test, a direct `ListState` scroll needs a
  `window.refresh()` to redraw the cached timeline before reading bounds.
