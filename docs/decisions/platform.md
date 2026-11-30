# Decisions: Platform

Part of [decisions.md](../decisions.md). OS support and process plumbing. Each entry is dated; newest at the bottom.

- **Minimum macOS: 14.** wry crashes on macOS < 14 for URLs with unusual characters. (2026-11-23)
- **`AccountsConfig::resolve` stays on the UI thread.** Measured on 2026-11-23 (Apple silicon, internal APFS, release
  build, `crates/skyelab-core/tests/resolve_cost.rs`): resolve() cost with 20 bindings is about 245 µs per call for an
  existing folder and 265 µs for a missing one. It runs on keystrokes in Settings' test field, on send and on folder
  changes, never per frame, so it stays synchronous. Limit: a binding on an unmounted or hung network volume makes
  each `realpath` wait for the volume's timeout and the UI freezes for that long; move resolve off the UI thread if
  that shows up. (2026-11-23)
- **Child output through temp files, not pipes.** On macOS std creates a pipe and sets close-on-exec in a second
  step, so a process another thread spawns in between inherits the write end, and a read to EOF waits for that
  process (a launch's `git config` once waited 22 minutes on a sibling agent). Every short-lived child SkyeLab reads
  (git, gh, simctl/adb, tailscale) goes through `skyelab_core::process`: stdin, stdout and stderr are unnamed temp
  files, read after the child exits. A test scans those crates for `.output()`, `wait_with_output` and
  `Stdio::piped()`. The agent's own pipes stay (they stream); nothing decides on their EOF alone: the pump also
  watches the agent's exit. The terminal env (which runs `git config` and reads accounts.toml) is built off the UI
  thread. (2026-11-23)
- **Windows agent tabs and processes.** wry turns InPrivate on with no profile name, and WebView2 shares one
  InPrivate session between the webviews of a user-data folder, so each agent tab gets its own private temp folder
  (a `WebContext`), removed with the tab; with `WEBVIEW2_USER_DATA_FOLDER` set (which WebView2 may prefer) an agent
  tab is refused instead. Each such folder is its own browser process group, which costs memory per agent tab. Agent
  tabs exist on Windows since orchestration runs there (a named pipe, see [orchestration](orchestration.md)).
  An agent runs in a kill-on-close Job Object (`win32job`), so Stop ends node and its tools, not only the
  `claude.cmd` shim. Limits: compile-checked only (`scripts/check-windows.sh`), not run on Windows; a process the
  shim starts before the job assignment (microseconds after spawn) is outside the job; a tab folder WebView2 still
  holds when the tab closes stays in the temp dir (a registry policy that pins the folder isn't checked either).
  (2026-11-23)
- **Children start with an empty signal mask.** std's spawn (posix_spawn and fork paths alike) copies the calling
  thread's signal mask into the child, and GPUI's background threads (libdispatch workers on macOS) block SIGCHLD and
  most other signals. Codex 0.172 started that way never saw its hook processes exit: a zombie hook, `hook/started`
  with no `hook/completed`, and the turn waited forever (3 of 3 turns in real run 4; clearing the mask made the same
  turn reach its approval in 9 s). `skyelab_core::process::exclusive`, which every spawn goes through (the PTY
  included), clears the calling thread's mask for the spawn and puts it back after, with nix's safe
  `pthread_sigmask`. Ignored signals are not reset: SkyeLab ignores none, and a launcher that does (`nohup`, a
  shell's `&`) passes them on as before. Test: `crates/skyelab-core/tests/child_sigmask.rs`. (2026-11-25)
- **Analytics is opt-in and allowlisted.** SkyeLab sends usage events to PostHog US Cloud only after the user says yes
  to a one-time question (Settings → Privacy changes it); "Not now" and Escape store no. Developers reading prompts
  and code in an ADE trust it with everything, so the default is off and the shape is closed: event names, property
  keys and string values come from fixed lists in `skyelab_core::analytics` (string values are `&'static str`, plus
  one charset-checked `Code` for crash modules and thread names), tested to hold no path, address or account id. A
  random install id with `$process_person_profile: false`; never `identify`. The project token is compiled into
  release and nightly builds (`option_env!("POSTHOG_PROJECT_TOKEN")`, package.yml's build and package steps), never
  read at run time; debug builds never send and log events instead (`SKYELAB_ANALYTICS_LOG`). Sending reuses the
  update check's rustls client (no posthog-rs, no second TLS stack): one `/batch/` POST every 30 s and a 2 s flush on
  quit, a failed batch dropped. Crashes go to a spool file sent at the next launch, never from inside the panic hook.
  Limits: PostHog sees the sender's IP (`$geoip_disable` keeps it from becoming a location); a Commit & push that fails
  counts against the commit; restored terminal tabs count as opened. (2026-12-01)
