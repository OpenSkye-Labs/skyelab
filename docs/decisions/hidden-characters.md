# Decisions: Hidden characters

Part of [decisions.md](../decisions.md). How a tool call whose input holds a hidden bidi, zero-width or tag character
is kept from running unseen, per provider. Each entry is dated; newest at the bottom.

- **Hidden-character hook on every Claude launch (#129).** Claude Code runs read-only commands (`echo`, `ls`) and
  calls a session rule covers without a `can_use_tool` ask, so SkyeLab never saw a command disguised with a bidi or
  zero-width character. Every Claude launch now carries, in the same per-launch `--settings` JSON as
  `deniedMcpServers` (never the account's own settings files), a PreToolUse hook (matcher `*`) running SkyeLab's own
  executable by its canonical absolute path, single-quoted for the shell: `'<exe>' --pre-tool-hook`. It reads only
  stdin (capped at 64 MiB), writes no file, logs nothing, and answers `ask` for any input or tool name holding a
  `skyelab_core::hidden_text::hidden` character (what `reveal` draws as a token; emoji joiners and variation selectors
  are not) or anything it can't parse (no `tool_input` included), never `allow`; otherwise it prints nothing. On
  Windows the path loses its `\\?\` prefix and takes `/`, unquoted when it has only plain characters, so PowerShell can
  run it too; not yet run on Windows. It is on every launch, Full access included, and keeps quiet when the hook input's `permission_mode` is
  `bypassPermissions`: leaving out the hook in Full access would have left a running agent switched to Ask without it
  (new threads start in Full access), and stopping the agent on that switch was too costly. A path that can't be one
  shell word (a control character) refuses the launch. About 17 ms a tool call with a release build (median of 50, of
  which about 9 ms is the shell itself; 23 ms in a debug build). A thread allow from any client (the phone, another
  machine) for such an input is narrowed to allow once in the app, and Claude's answer adds no session rule. Not covered: an account
  with `disableAllHooks`, and Codex and Cursor (their own check: #131 below). Title, commit and PR helper
  calls pass `disableAllHooks` as before and don't run tools. (2026-11-30)
- **Hidden characters for Codex and Cursor (#131).** Codex 0.172's PreToolUse hooks can only *deny* (`"ask"` is
  "unsupported", which Codex treats as a failure and runs the call; a hook timeout fails open too), and an untrusted
  hook doesn't run. So every Codex launch passes SkyeLab's own hook with `-c hooks={PreToolUse=[...]}` (matcher `*`,
  `timeout=3600`) and `-c features.hooks=true`, sends `hooks/list` before the thread opens, and puts exactly the listed
  `currentHash` under its `sessionFlags` key into `thread/start`'s `config["hooks.state"]` (session flags win over the
  account's own config field by field; `--dangerously-bypass-hook-trust` would also run the account's untrusted
  hooks). A Codex that doesn't list it, or lists it disabled, never opens the thread. The hook
  (`'<exe>' --codex-pre-tool-hook '<socket>' <token>`) stays silent for a plain call and, for a hidden one, connects to
  a per-process unix socket in a fresh 0700 dir, which serves only that launch's random token from a process inside
  that thread's Codex tree (`LOCAL_PEERPID` / `SO_PEERCRED`, then the parent chain). SkyeLab raises the normal
  approval card (Allow once / Deny only); the hook stays silent on allow and denies on anything else: no socket, no
  ack in 5 s, a reply that isn't exactly `allow`, a withdrawn ask, or its own deadline 60 s before Codex's
  `timeoutSec` (with a watchdog thread, so a stuck socket can't outlast it). Full access stays quiet (hook input
  `permission_mode: bypassPermissions`), as Claude's hook does: the user's choice, first planned the other way and
  changed before merge. The hook is on every launch so a switch out of Full access mid-thread is covered. Spiked against codex 0.172 with a fake model on
  localhost: the hook runs before `exec_command`, `apply_patch` through it, and MCP calls in all three sandbox modes,
  outside the sandbox. Not covered: an MCP tool's own name (Codex passes it rewritten, `sa\u202Ey` as `sa_y`), and
  Windows, which has no listener yet and denies every hidden call. Cursor's `-p` stream has no permission request and
  its hooks would need a file in the account dir or the repo, so outside Full access SkyeLab kills the process tree as
  soon as a hidden-character `tool_call` starts (or one too big to read) and ends the turn with an error showing the
  call escaped: best effort, since Cursor may have started it already. In Full access it only adds a warning row with
  the call escaped (Cursor's mode is fixed per process, one turn each). A real fix needs an ask channel in Cursor's stream or a hook location SkyeLab may
  write. (2026-12-02)
