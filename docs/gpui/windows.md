# GPUI rules: Several windows

Part of [docs/gpui.md](../gpui.md); the same rules apply.

- One entity can be drawn in two windows (a shared thread view), and a notify redraws both. But subscriptions made
  with `subscribe_in`/`on_focus`/`on_blur` (`ui::TextInput` makes them in `new`) run in the window that
  made them and die with it. A shared view re-creates its window-bound parts when another window takes it over
  (`ThreadView::attach`), and only one window (its owner) acts on its events, or two windows open two tabs.
- A shared view's `ListState` (scroll and row heights) would make both windows scroll together, so it keeps one per
  window (`thread_window::Lists`): splices and resets reach every list, `render` draws `window`'s, and a scroll the
  view starts (send, find, a failure) moves only its owner's. Add a window's list where the window starts showing
  it and drop it in `on_window_closed`.
- Never draw one entity's geometry-reporting element in two windows: an element that notifies whenever its
  drawn size changes (a canvas that notifies on a width change, a text input measuring itself) makes two windows of different sizes
  redraw each other forever (a test hangs in `flush_effects`; the app burns a core). The owner window draws the live
  input; another draws the draft as text and takes the prompt over on click (`render_borrowed_prompt`).
- Work that answers an outside caller (a delegated start's reply) never lives in one window's view: a
  `Global` holds the state and App-level `cx.observe` waits, so closing the window that took the call loses
  neither the answer nor the request id → thread map.
- A text input's focus and blink hooks are bound to the window that made it. A prompt moving windows keeps its one
  `ui::TextInput` and calls `rebind(window, cx)` (`thread_window.rs` `attach`): text, chips, selection and undo come
  along. Keep anything else the draft has (files, context chips) on the view, not in the input.
- Code that runs inside `ws.update(..)` must not read every workspace entity (that one is mid-update and panics):
  keep cross-window data (each window's saved layout) in the registry global instead.
- App-wide timed work (the scheduler) is one `Global` holding one `cx.spawn` task, started idempotently by whichever
  window claims the hub; each tick looks up the hub window then (`windows::hub_workspace`), so a closed window never
  takes the work with it and a second window never starts a second loop.
- `window.update(..)` fails ("window not found") when called inside that same window's update: a click handler, a
  view's `update_in`, `VisualTestContext::update`. Work that opens tabs on the hub window runs from the App level: a
  click hands it over with `cx.defer`, and a test drives it with `TestAppContext::update(cx, f)`, not `cx.update`.
- Find a closing window with `cx.on_window_closed`, not the root view's `on_release`: a test or a task holding the
  entity keeps it alive after its window is gone. Inside that callback `cx.windows()` no longer lists it.
- A window whose focused element moved to another window has no focus, so its key bindings stop: give the page the
  focus back when the window activates.
- `on_reopen` (the Dock icon with no window open) is on `Application`, before `run`, not on `App`. The last-window
  rule is GPUI's own `QuitMode::Default`: quit off macOS, keep running on macOS; don't add a hook for it.
- An `observe` that must act in a window (a notice when an observed view starts waiting on the user) uses
  `cx.observe_in(&view, window, ..)`: plain `observe` gets no `Window`, and `notify_attention` needs one.
- App-wide work that must outlive the windows (the scheduler's tick) runs on `cx.spawn` from `App`, keeps what it
  needs (the store) in a `Global`, and acts through `windows::hub_workspace`. With no visible window the hub is a
  hidden window (`WindowOptions { show: false, focus: false }`, `workspace::background`): opened when the last visible
  window on a store closes (macOS, or Keep running in background) and closed when a visible one registers, which takes
  the hub and the orphaned thread views. Hub calls, `send_prompt` and `push_system` need a `Window` and work in a
  hidden one; nothing else may treat it as a window: `window_handles` and the saved layouts skip it (its layout save
  would empty the saved list), so every "is a window open" check means a visible one.
- A hidden window counts in `cx.windows()`, and `QuitMode::Default` quits off macOS only when that is empty: open the
  hidden hub off macOS only when the app must stay up (background mode), or closing the last window never quits.
  `App::shutdown` clears windows without running `on_window_closed`, so no hub opens while quitting.
- A system notification's click runs `window.activate_window()` on the window that posted it before its `on_click`,
  which would show the hidden hub: from the hidden hub, the click opens a visible window (deferred, App level) and
  shows the thread there; the visible window's registration then removes the hidden one.
- gpui-macos sets no `applicationShouldTerminate:`, so logout and `terminate:` quit at once (on_app_quit hooks run);
  our quit dialog is only on the Quit action, and a hidden window doesn't hold up logout either.
- The macOS Dock icon's built-in Quit sends `terminate:` and skips the quit dialog; `set_dock_menu` adds our own
  "Quit SkyeLab" (the Quit action), which asks.
- In tests, a `VisualTestContext` whose window was removed panics on `update` ("window not found"); after
  `window.remove_window()` reach the app through `TestAppContext::update(cx, |cx| ..)`, and open a new
  `VisualTestContext::from_window` for a window opened later.
- An app-level action bound to a key (⌘Q's `cx.on_action`) runs inside the focused window's update, so that window
  can't be updated from the handler: open its dialog with `cx.defer`, and treat a `window.update` that fails there as
  "can't tell", not "no dialog" (`quit_guard::asking`). Tests send such actions with `TestAppContext::update`.
- Windows chrome (`ui::window_controls`): no title strip. The caption buttons are drawn at the window's top-right over
  the 52 px top row (as macOS puts its traffic lights in that row's start), and each top row that can sit under them
  reserves `WINDOW_CONTROLS_W` (the page header while the right dock is closed, the right dock's tab bar). Mark only
  empty top-row space as the caption (`ui::drag_area`): gpui-windows answers `HTCAPTION` for any point whose hit test
  includes a Drag hitbox, a button inside it only `prevent_default`s its press (not `stop_propagation`), so the press
  moves the window instead of clicking. A clickable child of a drag area goes in `ui::no_drag` (occludes it). Check the
  layout on macOS with `SKYELAB_VERIFY_WINDOWS_CHROME=1` (debug builds; the buttons are drawn, inert).
- A full-height element left of the dock (the left rail) shifts every window-x the dock's children see: compute drag
  positions from the dock container's `e.bounds.left()`. Workspace modal backdrops use `inset_0()` so the rail and
  status bar are dimmed and occluded too. On macOS the traffic lights reach past the 48 px
  rail, so the rail's top `TOP_ROW_H` band has no border or icons and matches the surface beside it.
- **Whether a window is in front: `cx.active_window() == Some(handle)`, not `window.is_window_active()`.** gpui-pre
  0.3.14's test window always answers `is_active` false, so a toast clock gated on it never ran in tests; the
  platform's active window follows `window.activate_window()` and `VisualTestContext::deactivate_window`. A new test
  window isn't the active one: a test that needs it in front activates it (the toast tests' hosts do).
- **A looping `timer(TICK)` fires once per `advance_clock` jump**, however long the jump: the next timer is set
  from the new time. Measure elapsed time with `background_executor().now()` between wakeups, not by counting ticks
  (also right in the app, where a busy frame delays a wakeup).
- macOS Accessibility hit tests (`AXUIElementCopyElementAtPosition`: VoiceOver, agent-desktop's point lookups) on a
  GPUI 0.3.14 window answer with the window itself at every point. `window_root` calls
  `skyelab_ax_sys::forward_hit_tests` once per window: the first adds an `accessibilityHitTest:` to GPUI's own class
  (`GPUIWindow` / `GPUIPanel`, by name; never AppKit's `NSWindow` / `NSPanel`) that asks the content view, and later
  windows of the class find it there. It does nothing off the main thread or without an AppKit handle (test windows).
  Probe it live with `AXUIElementCopyElementAtPosition` over a grid of points, main vs branch: make the tree active
  first (one `agent-desktop snapshot`), or GPUI answers with empty groups.

A standalone modal drawn in the workspace uses its own key context for Escape and registers a modal trap on the element that holds its focus handle. The workspace's Escape binding can otherwise take the focus back to the composer before a raw key handler sees it.

For a custom hover treatment on a kit Button, put the group on its wrapper and use `group_hover` on the button. GPUI allows one direct hover refinement and the Button already supplies it.

- A window that is fully covered, minimized, on another Space or on a sleeping display draws no frames: gpui-pre's
  macOS window stops its display link on `occlusionState` (`window_did_change_occlusion_state`). A window-only
  capture (`screencapture -l`) of it keeps the last frame shown, so a reply that streamed meanwhile looks like it
  popped in as one block when the window shows again (#289: frozen at "Working for 0s", then the whole reply at
  "Working for 10s" after a restore). Judge motion only on a window that stays visible: `SKYELAB_VERIFY_TOPMOST=1`.
- A synthetic file drop (`PlatformInput::FileDrop`) needs a painted frame between `Entered` and `Submit`: `Submit`
  becomes a mouse-up that only reaches an `on_drop` whose hitbox was painted under the drag. Sent in one update, the
  drop lands nowhere (#324, the `drop:` verify action waits 300 ms before `Pending` and again before `Submit`).
