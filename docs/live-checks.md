# Live checks of a fix

CLAUDE.md says UI changes are checked in the running app with `/loop-verify-ui`. These rules come from first fixes
that passed their tests and their own live check, then failed for the reporter. #49 and #104 were reopened twice,
and #122, #124, #125 and #127 once each.

| Issue | What the live check missed |
|---|---|
| #49 | No quit and relaunch. Then the fake answered a title in one line, where the real model answered in three. |
| #104 | Short names and no hover, where the reporter had a 13-letter project and the row's hover buttons. |
| #122 | Closed while the PR said it couldn't reproduce the reporter's window, and with the Changes half undone. |
| #124 | Read the state in Settings, not in the Connect dialog the user was watching. |
| #125 | Read focus with SkyeLab not frontmost: macOS reports no focus then. |
| #127 | A shallow repo, where the reporter's matching folder sat deep in the tree. |
| #182 | Topmost window only, at 900 and 1100 pt, with the fake agent, which reports no context meter. It saw the account cut to "Claude l…" and accepted it. At the default window, real Claude's meter left the account "● …" (#184). |
| #179 | Checked the fade with a tab cut part-way at the edge. The reporter's resting state has the active tab flush with the edge, and the fade there covered only padding. It also didn't read the hidden tabs' on-screen state or press them through Accessibility (#186). |
| #187 | Checked that a wide table scrolls, not that anything shows it can: no fade, so the hidden columns went unseen (#199). |
| #184 | Read the account and folder labels at every width, but not the model chip in the same row, cut to "Op…" (#198). Read every chip of the row. |
| #197 | Every Accessibility focus check since #125 ran a bare binary from a shell. A user's launch (Finder, `open`) makes the window key as it opens, and there AX named the window as focused, never the control. |
| #181 | Floated the sheet only by narrowing a window with the panel open and the sidebar closed, and read focus only after closing it. The reporter opened it from the header button with the sidebar open (#185). |
| #181 | Narrowed the window with nothing else open. With Settings open, the sheet's focus closed it (#200). |

## The rules

- **Run the issue's own steps, all of them**, including the points added in reopen comments. Run them first on the
  code before the fix: they must fail there. If they don't, you haven't reproduced the bug yet, so don't close it.
- **Launch the app the way users do, never the bare binary.** Package it (`cargo packager --release -p skyelab-app
  -f app` for a release build) and start it with `open -n --env HOME=<throwaway> [--env SKYELAB_…=…] <the .app>`, or
  open the nightly's .app the same way. A binary started from a shell opens its window inactive, and a window that
  becomes key later than a user's does hides bugs in what happens at launch (#197). For a debug build with the fakes,
  package it without `--release` and pass the `SKYELAB_*` variables with `--env`. Run `cargo build -p skyelab-app` first:
  the debug package copies `target/debug/skyelab` as it is, so a stale binary ships otherwise.
- **Sideways scrolls**: `SKYELAB_VERIFY_ACTIONS` takes `scroll:x;y;lines;sideways` (a fourth field, positive
  scrolls left), e.g. an unwrapped code block or a wide table (#339).
- **File and folder drops**: `SKYELAB_VERIFY_ACTIONS` (or its file) takes `drop:x;y;path|path`, a Finder-style drop
  of those paths at that window point (debug builds; the open panel can't be driven from agent-desktop).
- **Match the reporter's conditions**: window size (`SKYELAB_VERIFY_*` and the throwaway HOME's settings.toml),
  name lengths and counts, a quit and relaunch, hover, and the app frontmost when the check reads focus. Use the
  release build (`cargo run --release -p skyelab-app`) when the report came from a nightly or a release.
- **Open a surface the way the reporter does, from the default layout**: the header button or the key, with the
  sidebar and panels as a new window has them, not only the state a resize or a test helper leaves. For a modal,
  read the focused element through Accessibility right after it opens, with the app frontmost (#185).
- **Read every label the change touches at the default window as well as the narrow ones**, with the data a real
  session has (`context` for the meter, real-length names). A cut label must keep six letters or show its short
  form (docs/gpui/fitting.md, the stub rule), so "it stays inside the window" isn't the pass condition (#184).
- **When a fake can't answer the way the real CLI or model does** (a multi-line reply, a prompt the real CLI
  shows), extend the fake first, then check. Name what the fake still can't do in the PR.
- For a Usage loading capture, use `SKYELAB_VERIFY_USAGE_LOADING=1` in the debug bundle. It gives the normally brief store read six seconds on screen.
- **Remote machines: two debug instances on one Mac**, never a real tailnet. Each gets its own throwaway `HOME` and its
  own fake `SKYELAB_TAILSCALE_BIN` whose `status --json`, `cert` and `whois` answer for loopback (the shipped
  `fake-tailscale.sh` answers only `status`, so the sharing side can't start on it). Debug builds only, each
  refused at launch (exit 2 with the reason) when malformed, never ignored:
  - `SKYELAB_VERIFY_DAEMON_PORT=<1-65535>` on the sharing instance: its daemon's port, so several share at once.
  - `SKYELAB_VERIFY_PROTOCOL_MINOR=<n>` on the sharing instance: its hello says protocol 1.n (n at most this build's),
    to check how a client handles an older machine.
  - `SKYELAB_VERIFY_REMOTE_HOSTS=<name=ip:port,...>` on the connecting instance: each listed MagicDNS name is dialled
    at that loopback address (loopback only, no DNS). Names not listed resolve as usual, loopback still refused.
  - `SKYELAB_VERIFY_REMOTE_CA=<ca.pem>` on the connecting instance: the listed names' certificates must chain to this
    CA instead of the public roots. It needs `SKYELAB_VERIFY_REMOTE_HOSTS`; other names keep the public roots.

  TLS 1.3, the exact-name check, whois on both sides and device approval all still run.
- **Write it in the PR's "Live check" section**: the build, the window size, frontmost or not, the steps, and the
  data shape. A reviewer can then see what wasn't covered.
- **`Fixes #N` only when every point of the issue is done.** Otherwise write `Refs #N` and list what's left, so
  GitHub doesn't close an issue that is half fixed.
- **Each point gets a regression test at the reporter's conditions** where a test can reach it (the Changes list at
  #122's window: `changes_list_width_test`).

## More fake-claude prompts

CLAUDE.md lists most of `fake-claude.sh`'s prompts; it is at its size cap, so newer ones are here.

- `suggest`: a plain turn, then, only when the launch passed `--prompt-suggestions true` (Settings → Chat → Labs →
  Suggest next prompt), Claude Code's `prompt_suggestion` line "run the tests next" (the composer's ghost text).
