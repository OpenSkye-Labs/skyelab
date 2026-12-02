# GPUI rules: Keyboard and focus

Part of [docs/gpui.md](../gpui.md); the same rules apply. Rings and landings: [focus-ring.md](focus-ring.md).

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
  keystroke hook on the root runs a Tab no binding took, in its own window only (`window_root_keys_test.rs`). A focus
  on a handle that isn't drawn dispatches from there too: the hook counts it as none (`ui::focus_is_live`, #225).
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
  (`BodyScroll`); the new one stands aside there. A dock strip scrolls the focused tab in (`dock/tabs.rs`). A row
  scrolled wholly out keeps a focused control in it (rule 2 below). **Undrawn rows have no tab stops**: a GPUI
  `list` paints only the rows in view (its overdraw is measured, not painted), and tab stops are registered at paint.
  So while a reply streams in taller than the view, with no controls yet, Shift-Tab from the composer passed the
  whole timeline (#190). `timeline_entry` notices a Shift-Tab that leaves the composer stack past the rows while
  rows sit above the view, scrolls the list up just far enough for the row above to draw, puts the focus back and
  runs Shift-Tab again (up to four rows, one a frame); the reveal then shows the control it lands on. In a test, a direct `ListState` scroll needs a
  `window.refresh()` to redraw the cached timeline before reading bounds.

## Focus model

Five rules, one owner each. `workspace/focus_walk_test.rs` (the ratchet) walks Tab and Shift-Tab over the sidebar,
a thread with four turns (also scrolled to its top with the Scroll to end pill showing), the empty tools sheet, a side
chat narrowed into a sheet while its prompt has the keys, the Changes panel, and Settings closed with Esc; and F6 round the empty
new-thread page, a thread with turns and one with a side chat; a new surface goes in there. An F6 landing that isn't a
kit stop must be the area's root as a named region with a role ("Sidebar", "Conversation", "Side chat", #218). An F6 area with nothing to land on (a conversation with no rows) is left out of
the cycle: F6 to it focused the thread's bare root, and assistive tech reported the window (#214).

1. **Every Tab stop is a named, visible kit control.** It reports itself through `focus_scroll::track_focused` (kit
   buttons do, as `TrackedButton`), so the reveal and the ratchet see it. A container that takes the keys without a
   control in it (a panel's root, #185, #206) is a named Group drawn with `track_focused`, never a bare handle.
2. **A focused row stays drawn (#194).** `FocusableRows` gives each row of a GPUI `list` a handle through
   `ListState::splice_focusable`; GPUI then keeps a row holding the focus drawn after it scrolls out, so its control
   keeps the focus, its ring and its AX node. Every `reset`/`splice` of such a list goes through `FocusableRows`, or the
   handles drift off their rows. GPUI draws the kept row after the visible ones, so a Tab from it would follow paint
   order: `list_walk` first scrolls it back in, then steps. At a list's end that slot is inside its bottom padding (the
   timeline's room for the composer), so the kept row was painted there as a ghost reply (#221): rows go through
   `FocusableRows::wrap`, which draws the kept row far below, clipped, and `note_kept` (a canvas ahead of the list) says
   which one it is.
3. **Tab walks a list as if every row were drawn (#209).** `ListWalk::walks_tab` registers a list. A step that starts
   in it and would leave it while undrawn rows remain that way scrolls the list (half a view down, one row up),
   puts the focus back and steps again after the frame, up to 8 times per press; a press made meanwhile waits its turn.
   Tab from above lands on the list's zero-size entry stop (drawn ahead of the rows) and goes on from row 0, so rows
   without controls at the top can't make Tab skip the list; Shift-Tab passes the entry stop. A climb that scrolls
   the focused row out steps on from the entry stop, never from the kept row. The sidebar's thread list is one roving
   stop instead (`panels/sidebar_keys.rs`): Up/Down move, Return opens, the menu key and Shift-F10 open the row's menu.
   So are the Changes file tree and its diff (`changes_keys.rs`, #231): one handle each, on the cursor row's control.
   A `uniform_list` first draws one row alone to measure it, so a stop chosen while drawing must never write the
   cursor (that pass reset it to row 0); record the rows drawn and resolve the cursor against the last pass.
   Tab back in lands on the row that last held the focus; the shown thread's row only before any did, or once that
   row is gone. Shift-Tab from the composer of a thread scrolled up goes to the list's end first, so it starts at the
   last row as it does at the end, not on the Scroll to end pill or the last row drawn; that climb back goes on past its
   cap until it reaches the rows the reader was at (#220).
4. **The focus never ends on nothing (#210, #185).** `Workspace::land_focus` (`focus_landing.rs`, on GPUI's
   `on_focus_lost`) puts it in the thread whose view holds `window.focus_lost_restore_target()`: its next waiting
   card's Deny (`ThreadView::land`; never an Allow, so a double Return or a card swapped in under the focus can't
   approve a command unread), else its prompt; else the floating tools panel's shown control; else the shown
   thread's prompt (a focus lost outside any thread never lands on a card). It does nothing while the window is inactive (`on_focus_lost` sees a background window
   too; a fixture window is inactive until `activate_window()`) or a dialog is open. Claude Code asks one call at a
   time: the next card arrives after the answer's focus landed on the prompt, so `ThreadView::card_arrived` moves it
   on to that card's Deny only while the prompt still has it, empty and untouched since (#219). A sheet that began to
   float with the keys already in it has no focus to give back: its close lands on the thread's prompt (#222).
   **A hidden region hands the keys to a named target**: the tools panel or sheet, Settings, the details card,
   Devices and a terminal's last tab call `Workspace::rehome_focus` (the shown thread's prompt; the page's own focus
   only on a page without a thread), never `self.focus` directly (#226). **The keys never go dead (#225)**: GPUI
   fires focus-lost only when a frame with a focus path is followed by one without, so a handle focused while undrawn
   (by `land_focus` itself, or while the window was in the background) leaves every key starting above the
   workspace's context, ⌘K and F6 included. The workspace's keystroke interceptor (`revive_keys`) lands such a focus
   and runs the key again only when it navigates or is a ⌘/⌃ chord that doesn't send or edit the draft (`replays`):
   a Return, Space, ⌘-Return or typed text aimed at a control that went away must not send or change the prompt.
   Tab is the root's. `land_focus` checks its target two frames later (next-frame callbacks run before their draw),
   and leaves a focus that moved on. `focus_rehome_test.rs` is the ratchet.
5. **No key reaches anything under a modal (#230).** A layer that covers the page is a `modal_trap` (the tools sheet,
   Settings, the dock tab's and machine menus; the sheet only while open, not sliding out) or a dialog. The kit's guard (`ui::modal_guard`, installed by `WindowRoot` in every
   window) runs before any binding: a key pressed while the focus sits outside the open layer moves the focus in (its
   `on_land`, else its first stop) and is swallowed; navigation and Esc replay. A menu opened from a modal but drawn
   elsewhere is a `modal_trap` of its own, or the guard takes its keys. The guard is the backstop, not the fix: a
   relaunch that restored the sheet open put the caret in the prompt behind it, because the thread page's async load
   called `focus_prompt` after the sheet floated (rule 4's landing only acts on a lost or dead focus). A page shown
   under a floating sheet leaves the keys in the sheet (`Workspace::focus_sheet`); `launch_sheet_focus_test` and
   `modal_key_guard_test` are the ratchets.

Test notes: a fake agent replays the real one's event order (`fake-replies.sh`'s `two` asks one call at a time as
Claude Code does; `two-upfront` is the order it never sends). A snapshot's `focused` is true on every observed
ancestor of the focus, so take the focused element with `test_support::focused_node`, never the first focused
snapshot. A keyboard click fires on key-up, and `simulate_keystrokes` sends only the key-down, so press a focused
button with `focus_rig::press`. The rig installs no window-bounds observer: after `simulate_resize`, call
`focus_rig::resize`, which refits the right dock as the app does. A one-panel dock group draws no tab strip, so its
keys rest on the panel's root (rule 1).

A control reachable only by mouse is a keyboard gap even when a menu item or binding duplicates part of it: the dock
header's Maximize and "…" buttons were `tab_stop(false)`, so the panel's menu (Split, Restore) had no keyboard path
(#227). Header buttons are stops, and a sheet's menu offers the sheet's own close ("Close tools panel"): its
backdrop is outside the focus trap, so without the item Esc was the only keyboard close. A test that walks a sheet advances the clock past `motion::SHEET` first: mid-slide
the sheet sits `SHEET_SLIDE` px past the window's edge, and its rightmost stop reads as outside the window.
