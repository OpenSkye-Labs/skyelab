# GPUI rules

GPUI is pre-1.0 and its API breaks often. These rules keep us on one consistent version and out of the known traps.
When in doubt, the source of truth is the pinned crate's own code and examples (`~/.cargo/registry/src/*/gpui-pre-0.3.14/`)
and how Zed uses it, not blog posts or memory.

GPUI now lives in its own repo, https://github.com/zed-industries/gpui (it used to be `crates/gpui` in Zed), and may
publish its own crate releases as crates.io `gpui`. Read it there for GPUI itself, and Zed's `crates/ui` for how a
component crate is built on it. We follow the `gpui-pre` pin (a snapshot of that code) that gpui-webview needs, until
GPUI Kit (gpui-webview's family) moves to the official `gpui` crate; then we move with it.

## Version pin

- We use **`gpui-pre` =0.3.14** (a snapshot of GPUI main, aliased as `gpui`) + `gpui-pre-platform`, because
  `gpui-webview` 0.11 (the browser pane) pins exactly that through `gpui-kit` 0.11. The kit is ours (`skyelab-ui`): no
  desktop crate depends on gpui-component or gpui-kit-assets, and gpui-base comes in only through gpui-webview
  (`scripts/check-kit-crates.sh`, run in CI and the gate). crates.io `gpui` 0.2.x is a year stale; don't use it.
- To bump: read the `gpui-pre` requirement in the new gpui-kit release's `Cargo.toml` (gpui-webview's dependency).
- All three (`gpui-pre`, `gpui-pre-platform`, `gpui-pre-apple`) are pinned in `[workspace.dependencies]`. **Bump them together with gpui-webview, in one PR, and nothing else in it.**
- The same PR re-ports gpui-mobile: raise the same pins in `mobile/Cargo.toml`, regenerate the patches in
  `mobile/upstream/` against the new `gpui-pre` (see [mobile/UPSTREAM.md](../mobile/UPSTREAM.md)), and build `mobile/` for
  iOS and Android. The mobile CI workflow checks both.
- Never add a second GPUI (a git dep on zed, `gpui-fast`) alongside. Two GPUIs = two `App` types = compile errors.

## Mental model

- `App` owns all state. Views are `Entity<T>` created with `cx.new(|cx| T { .. })`, and `T: Render`.
- `render(&mut self, window, cx)` is a pure function of state. It runs on every `cx.notify()`. Keep it cheap:
  no I/O, no sorting big lists, no allocation you can cache.
- Stateless reusable pieces are `#[derive(IntoElement)]` + `RenderOnce`. Use an `Entity` only when the thing has state
  that outlives a frame (focus, scroll, input text, async work).
- Build each window's root view with `ui::window_root(content, window, cx)` and call `ui::init(cx)` and
  `ui::bind_keys(cx)` once at startup. Otherwise dialogs, Tab, the selection and theming don't work.

## State and updates

- Mutate via `entity.update(cx, |this, cx| { ..; cx.notify() })`. Call `cx.notify()` only when something visible changed.
- Cross-view communication: `impl EventEmitter<E> for T`, `cx.emit(e)`, `cx.subscribe(&other, ..)`. Prefer events over
  views holding `Entity`s of each other. Keep the returned `Subscription` in a field, or it is dropped and stops firing.
- Shared app-wide state (settings, accounts): `impl Global` and `cx.set_global` / `cx.global::<T>()`, sparingly.
- Never `observe` something that you then `notify` from in the same chain. That's an infinite re-render.
- Never call back into an entity while it is being updated: a callback run from inside `x.update(..)` or `x`'s
  render (a paste hook, a panel's title, a submenu dismissing its parent) that reads or updates `x` panics with
  "already being updated". Run the callback before or after the update, draw that part as a `RenderOnce`, or let
  each entity change only itself (the child menu closes itself, then tells its parent). Test the callback that
  touches the owner; it came up in the menus, the dock and the text input (stages 3, 5b, 6c-1).
  Walks over a parent/child chain count too: a handler on a middle menu that walked up to the root and back down
  read itself (#65, a click in a third-level menu); walk down from `self`, and up through the parents only. A child
  that reads its owner (`owner.upgrade().read(cx)`) panics when the owner calls into it from its own update (R8: the
  branch picker's reload, run from the thread view's footer update); the owner hands the child what it needs.
- An entity lives while anything holds a strong `Entity` to it (another view, a test, a task), so dropping your own
  handle doesn't run its `Drop`. A resource that must end when the user leaves it (a remote machine's forwarded ports
  and their listeners) is released explicitly at that point (`switch_environment` calls `drop_forwards`), not only
  in `Drop`.

## Async

- UI-thread async: `cx.spawn(async move |this, cx| { ... this.update(cx, |this, cx| ..)?; })`. `this` is a
  `WeakEntity`, and `update` fails if the view is gone. Propagate that, don't `unwrap`.
- CPU/blocking work: `cx.background_spawn(async move { .. })`, then hop back with `this.update`.
  That includes a "tiny" file read inside a `cx.spawn` loop: an `await` in `cx.spawn` runs the code between awaits on
  the main thread, and one `std::fs::read_to_string` that stalled on a busy external disk froze the app and Quit
  (the verify actions file poll). Do the read in `background_executor().spawn` and await it.
- N background jobs that each hop back on their own finish in any order, so state they append to (dock tabs) comes
  out shuffled (saved terminal tabs came back swapped on 11 of 30 test seeds). Start the jobs side by side, then
  await them in the wanted order from one `cx.spawn` (`terminal_restore::open_saved_terminals`), and test it with
  `#[gpui::test(iterations = 30)]`.
- **Never hold a `read`/`update` borrow across an `.await`.** Copy out what you need, await, then update.
- A `Task` is cancelled when dropped. Store it in a field (`_task: Task<()>`) to tie its life to the view, or `.detach()`
  only for true fire-and-forget. Agent processes, PTYs and network streams belong to a stored task, never a detached one.
  The one exception is a pump whose life is its channel's: a remote terminal's input task (`terminal_remote.rs`)
  is detached and ends when the `Terminal` (the sender) drops, because the drop's last message (`Close`) must still be
  sent; a task stored on the pane would be dropped with it and leave the shell running on the other machine.
- Feeding a view from outside its own loop (a remote terminal's bytes): give the producer a `Send` handle that writes
  the model and then sends the same wakeup event the view already batches (`RemoteFeed`), instead of a second
  channel into the view. Output keeps one `notify` per burst, and the view needs no remote branch.
- A callback that has no `Window` (an observer) but must call something that needs one (`submit_remote`): leave the
  callback with `cx.defer`, then `window_handle.update(cx, |_, window, cx| ..)` (`side_chat::ask_when_ready`).
- `cx.on_app_quit` futures get 200 ms in total (`SHUTDOWN_TIMEOUT` in gpui-pre), then the process exits mid-await. Work
  that must finish on quit (the analytics flush, a TLS POST) runs synchronously in the hook's closure, which runs
  before that clock starts, and returns `async {}` (`analytics::consent::install`, `debug_mode::finish_on_quit`).
- Don't use tokio inside GPUI views. GPUI has its own executor. If a crate needs tokio (e.g. a server), run it on its
  own runtime thread and talk to the UI through channels.

## Elements

See [gpui/elements.md](gpui/elements.md), and [gpui/fitting.md](gpui/fitting.md) for layout that depends on a
container's width (measuring it, fitting a label, a popover trigger of our own), and
[gpui/fitting-names.md](gpui/fitting-names.md) for cut names, scroll cues and the stub rule (#184).
Menus inside list rows and hover-only overlays: [gpui/overlays.md](gpui/overlays.md).
Untrusted image bytes and the decode limits: [gpui/images.md](gpui/images.md).
Code and diff rows (syntax colors, wrapped rows in a scroll box, render-time entity access):
[gpui/code.md](gpui/code.md).

## Redraw discipline

See [gpui/redraw.md](gpui/redraw.md).

## Several windows

See [gpui/windows.md](gpui/windows.md).

## Keyboard and focus

See [gpui/keyboard.md](gpui/keyboard.md) and [gpui/focus-ring.md](gpui/focus-ring.md).

## Animation

See [gpui/animation.md](gpui/animation.md).

## Native webviews

See [gpui/webview.md](gpui/webview.md).

## Accessibility

See [gpui/accessibility.md](gpui/accessibility.md) and, for the checks that span every surface, [gpui/accessibility-checks.md](gpui/accessibility-checks.md).

## SkyeLab's own UI kit

How kit components, windows and dialogs are built: [gpui/kit.md](gpui/kit.md).
Text fields and text areas (ours, the composer's too: inline tokens, read-only, paste hook; the code editor too, the file preview's since 6d-2c): [gpui/text-input.md](gpui/text-input.md); Markdown: [gpui/text-input-markdown.md](gpui/text-input-markdown.md).
Virtualized lists (selection, row heights): [gpui/lists.md](gpui/lists.md).
Window text selection (`ui::selection`, the two engines, Cmd-C): [gpui/selection.md](gpui/selection.md).

## Testing

- Logic goes in `skyelab-core` and gets plain `#[test]`s. Views stay thin.
- View behavior: `#[gpui::test] fn t(cx: &mut TestAppContext)` with the `test-support` feature in dev-deps.
  Use `cx.add_window_view`, `simulate_keystrokes`, `run_until_parked`. The executor is deterministic, so no sleeps.
- **A gpui test runs background tasks on the test's own thread**, so a thread id can't prove work ran off the UI
  thread. Record `cx.background_executor().is_main_thread()` from inside the `background_spawn` closure instead (the
  test scheduler sets it false while a background task runs; a `cx.spawn` would record true):
  `files/tree_filter.rs`, `filter_ran_on_main`.
- Two background tasks have no order in a test: a write and a later read of the same row (a draft cleared, then a
  new draft reading it) land either way, and one unrelated extra task (a network call) changes which. Order them in
  code, or `run_until_parked` between them in the test (`remote_view_test`, a moved draft).
- A read that fails must not leave its item "not loaded" when every flush reads what isn't loaded: a folder tree whose
  root can't be listed (another machine refusing it) re-read it forever. Keep it empty with its error until Refresh
  (`files/tree.rs`, `landed`).
- `VisualTestContext::dispatch_action` runs until parked, so background reads have already landed when it returns. To
  assert an in-between state (a Loading row), call the handler inside one `update_in` and read the state there
  (`gh_pages_test.rs`).
- Pointer tests: give the target `.debug_selector(..)`, get it drawn (`cx.notify()` after changing state directly,
  then `run_until_parked`), and drive it with `cx.debug_bounds("..")` and `simulate_mouse_down/move/up` at its center.
  `debug_selector` records only with debug assertions on: `mobile/` turns them off in dev (Android emulator), so its
  `[profile.test]` turns them back on, or every `debug_bounds` is `None`.
  A button's id is not a debug selector: give `ui::Button` its own `.debug_selector(..)`, or wrap it in
  `div().debug_selector(..).child(button)` (`thread_failure.rs`, the account card), or `debug_bounds` finds nothing.
  In a `flex_col` the wrapper stretches across the row: give the column `items_start()` when a test clicks the
  wrapper's center (`ui/button_test.rs`).
- Painted geometry is snapped: `window.painted_quads()` are in device pixels with each edge rounded (halves toward
  zero), and an element offset (a bounce's stretch) lands on device pixels too. Compare a moving quad against an
  expected value snapped the same way, or a 0.01 px check fails on a correct build (`scrollbar_motion_test.rs`).
  A hit area's right edge is outside it (`Bounds::contains`): point 1 px inside it in a test.
- `#[gpui::test]`'s teardown "quits" with `cx.update(|cx| cx.quit())`, which is `App::quit` on the test platform: a
  no-op. The app is never shut down, so no window drops, no `on_app_quit` hook runs, and nothing a view started ends
  until the test's process exits (one test's under nextest; under `cargo test`, ~200 fake agents by the end of the
  app suite). `workspace::init` calls
  `test_wait::shut_down_at_test_end`, which runs `App::shutdown` when the test's thread ends; a test that starts
  processes without `workspace::init` calls it itself.
- `TestAppContext` runs `background_spawn` work one task at a time on the test dispatcher, so two blocking
  background jobs (two `gh` reads) never overlap there: a held one blocks the other. Stage a race by recording the
  newer side's result (`PrLanded::mark` in `pr_newest_test.rs`), not by holding a fake process.
  The same goes for a fake that never answers a background probe: `fake-claude-delegate.sh` ignored the usage poll's
  `get_usage`, so each account's poll held that one thread for `usage_limits`' 20 s deadline and every later read
  queued behind it (a 47 s test, 4 s once the fake answered). A fake answers every request its CLI would.
- Tests that wait on real processes or threads (a fake agent, gh, a shell, a daemon) must hold at load 30–40, where
  a process starts seconds late:
  - Wait for the exact thing you assert, with `crate::test_wait::wait_until` / `wait_ticking` (60 s by the clock).
    Never wait for one event and then read another once: a mode flip, a "busy" flag or the first half of a line
    comes before the reply, the command name or the rest of the line (`questions.rs`, `probe.rs`, `view.rs`).
  - No fixed `sleep` before a positive assert, no poll loop bounded by an iteration count, and no helper that
    quietly returns when it runs out of time: it must fail with what it waited for.
  - Short timeouts belong only to the behavior under test. A test harness's own budgets (the daemon's gate
    timeout, socket read timeouts, `recv_timeout`) stay long; only the test about that timeout shortens it.
  - An "under N s" bound sits halfway between the fast path and the slow path it rules out (a 300 s idle
    timeout, a 20 s hang), never just above the fast path. A lower bound measured from the first event is safer
    still: load only stretches it (`backoff.rs`).
  - Waiting for a fake's output file: wait for the file the assert reads, or for something written after it.
  - `wait_until` runs the executor one task at a time against its deadline, never a bare `run_until_parked`: work
    woken from another thread (a folder watch) faster than it runs never parks, and `run_until_parked` then spun
    past nextest's 180 s kill with no message (#242, Windows). A test's own polling loop does the same.
  - A test that runs a real folder watch (`folder_watch::init`, itself or through a helper) never runs the executor
    unbounded, in its body or in any helper it calls. That means no `run_until_parked` or `advance_clock`, and no gpui
    helper that ends in a bare `run_until_parked`: `add_window_view` / `add_empty_window`, `dispatch_action`,
    `simulate_keystrokes` / `simulate_input`, and `simulate_event` with everything built on it (`simulate_click`,
    `simulate_mouse_*`, `simulate_modifiers_change`). Use `crate::test_wait`'s `settle`, `wait_until`,
    `window_view`, `act` and `keys`: each sends through the non-draining call underneath (`add_window`,
    `Window::dispatch_action`, `Window::dispatch_keystroke`), then settles with the 60 s deadline. A mouse event goes
    through `window.dispatch_event` in `cx.update`, then `settle`. `deactivate_window` has no such path
    (`TestPlatform::set_active_window` is crate-private), so blur only in a test without a real folder watch.
    One bare `run_until_parked` between two `wait_until`s hung the Files tree test on Windows (#267) after #242 had
    bounded only the shared waits. `test_wait_watch_test` fails on any of these calls, following the test's helpers
    into the `*_test` modules it imports (aliases included).
  - A watcher's "ready" (or "not ready yet") must mean its OS watch is in place, and a watch added for a new path
    (a `.git` that just appeared) is followed by a read of what it covers: a change made before the watch sends no
    event. `git init` makes `.git` first and fills it later, so a check in between found no repo and nothing woke
    the watcher again (#242, Linux). Prove such a race with a pause that forces the bad order in the test.
  - Never wait for an in-between state by polling: one `run_until_parked` can take over a second under load, so two
    events land between polls and a wait for `count == 1` never matches (`delegation_turns_test.rs`). Make the fake
    hold its next answer until the test writes a go-ahead file (`.fake-go` in `fake-claude-turns.sh`), or, for a
    transient UI state like streaming rows, record it from `cx.observe` on the view (`delta_store_test.rs`).
  - Keystrokes for a `secondary-` binding are `secondary-…` in the test too: `cmd-` is ctrl's binding only on macOS.
    `ui/keystroke_spelling_test.rs` fails on a bare `"cmd-c"`-style edit key in a test outside a macOS branch.
  - A parity test presses the key both engines bind on that OS, read from the reference's table, not `cmd(…)` by
    analogy. The text input's parity tests (frozen since stage 8j) learned it: off macOS gpui-base redid on `ctrl-y` only (ours
    also on `ctrl-shift-z`), and went to the text's ends on `ctrl-home`/`ctrl-end` (`cmd-up` became `ctrl-up`,
    bound by neither, so the test compared two no-ops). Use the harness's `redo()`, `to_start()`, `to_end()`.
- `fake-claude.sh` replays a canned opening turn, result included, before it reads the first prompt, and SkyeLab
  counts that result as the prompt's turn ending: status can go `running`, `idle`, `running` before the fake sees
  the prompt. To know the fake is in the prompt's turn, wait for its echo of the prompt line (`"content":"<prompt>"`
  in an Unknown event), never for `status == "running"` (`outside_mcp_reach_test.rs`, Linux CI). A first prompt
  the fake also answers (`turn`) gets a second result, which ends whichever prompt is sent next if it lands
  after it: warm up with one the fake never answers (`waiting()` in `approval_one_interrupt_test.rs`).
- A test thread that blocks on an answer the app's UI thread must give (a socket client waiting for a reply that
  goes through `OrchCall`) deadlocks: the test thread is the UI thread. Poll with a short read timeout and
  `cx.run_until_parked()` between tries (`outside_harness.rs` `call_in`), and block only from a spawned thread.
- For the same reason a blocking gate inside a `background_spawn` task deadlocks the test; to land something between
  two steps, run it from a `#[cfg(test)]` hook at that spot (`outside_mcp::BEFORE_SAVE`).
- `ui::open_dialog` needs a window built with `ui::window_root` (it panics in debug otherwise): a test whose flow
  opens a dialog builds its window as real ones are (`cx.add_window` + `CachedWorkspace` + `window_root`), and focuses
  the workspace so `dispatch_action` reaches it.
- A finished turn folds its tool rows under "Worked for …": a test that finds or clicks a tool row's
  `debug_selector` waits for the turn to end, then opens the fold (`toggle_tool(&timeline_fold::fold_key(items,
  done))`), or `debug_bounds` finds nothing (`skyelab_tool_link_test.rs`). A link inside a clickable row calls
  `cx.stop_propagation()` in its `on_click`, or the row's own click (fold or expand) runs too.
- Visual or behavior check of the real app: `/loop-verify-ui`, by the rules in [live-checks.md](live-checks.md).

## Platform notes

- macOS needs the Xcode Metal Toolchain (see CLAUDE.md). Linux needs X11 for the webview (WebKitGTK has no Wayland
  embedding in `gpui-webview`). Native webviews draw over GPUI overlays, so don't put menus over a webview
  ([gpui/webview.md](gpui/webview.md)).
- iOS: our pinned `gpui-pre-platform` already includes the experimental `gpui_ios`. Android: no official support; we use
  longbridge's `gpui-pre-mobile`, ported to our pin. A GPUI bump means re-porting it. See [mobile.md](mobile.md).
