# Terminals on another machine (protocol 1.13)

T3 runs `terminal.*` on the machine that owns the project; SkyeLab does the same. ⌘J (or **New terminal**) on another
machine's thread or new-thread page opens a shell **on that machine**, in the same bottom panel, tabs, splits and keys
as a local terminal. Run script (the palette's **Run script: …**) runs that project's script there.

## The wire

- `terminal_open {terminal_id, project_id, thread_id?, script_id?, cols, rows}`: the client names its own
  `terminal_id` (unique on its connection), so output that beats the `Ok` is never lost. The device sends ids only,
  never a path: the serving machine picks the folder (the thread's own folder, its worktree, or the project's).
- `terminal_write {terminal_id, data}` (standard base64, at most 64 KiB decoded per write: `MAX_TERMINAL_INPUT`,
  checked before decoding), `terminal_resize {terminal_id, cols, rows}` (clamped to 1–1000), `terminal_close`.
- Pushed `ServerMessage::Terminal`: `output {terminal_id, data}` (raw bytes, base64) and `exited {terminal_id}`, only to
  the connection that opened it.
- `Project.scripts` (1.13): each script's id and name. The command stays on the serving machine, which types it
  (trimmed; a line break left inside is refused, saying so). Adding or removing a script changes its project in the
  shell stream, so a device's list follows.
- A client never sends these to a machine older than 1.13: `Client::terminal_open` fails at once with "update SkyeLab
  on <machine>".

## What the serving machine checks (`daemon/backend_terminal.rs`, `serve_terminal.rs`)

- Every call needs the device's **Terminal** scope (R5's exhaustive call → scope map); with it off, nothing reaches the
  store or the disk. Turning it off mid-session ends that device's shells at once (`access::set_scopes`), silent ones
  too; their `exited` still goes out, so the panes say so, and every later call is refused.
- What the scope grants: **any command as this machine's user**. The folder checks pick where the shell starts and
  which account's env it gets; they don't confine the shell (it can `cd` anywhere). Settings → Sharing & access says so
  under Allowed devices.
- The project must be listed there and its folder reachable by R5's rules (`folders::Reach`: not hidden, not app data,
  SkyeLab's own or an account's folder). A thread must be that project's, and its terminal opens in the folder its row
  records, which must be the project's folder or inside it (SkyeLab's worktrees are `<project>/.skyelab/worktrees`)
  and not denied. The folder must resolve to an account there, and a thread's to its own account; there is no default.
- The shell starts exactly as a local terminal does: `skyelab_terminal`'s env filter (the parent's env minus
  everything outside `skyelab_core::env::terminal_allowed`) plus `skyelab_core::terminal_env` for the folder's account
  (`AccountsConfig::launch_env` there). A parent `CLAUDE_CONFIG_DIR` or secret never reaches it.
- At most `MAX_TERMINALS_PER_DEVICE` (8) per device across its connections. A terminal counts from the moment its open
  is asked until its shell is reaped: while it opens it is a slot (`peers::TermSlot`), and once its shell starts it is
  counted in `Access::live_terminals` until `RawPty`'s end (hangup, grace, kill) has reaped it, however it was closed. A
  close sent while it opens marks it closing, and the open then ends the shell. A shell that exits while it opens is
  noted, and the open then fails instead of placing a dead shell. The Terminal scope is read again when the slot is reserved, under the same locks
  `access::set_scopes` takes, and the slot is checked again before the shell spawns and when it is placed. A script is
  typed only into a shell that has its slot.
  Output is read into a 64-chunk queue per connection: a slow client slows its shells instead of growing memory. The
  connection reads it after thread events, so a shell printing fast never starves them.
- Each terminal lives on its connection's peer entry: the connection ending (closed, idle, Disconnect, Revoke, sharing
  off) drops them, and dropping one hangs up the shell's process group, then kills it after 300 ms. A process the user
  detached on purpose (`nohup`, `setsid`) can outlive it, as with a local terminal.
- Input and output are never logged; only the method name and size reach the debug log.

## This machine's side

The bytes from the other machine go through the same emulator (alacritty's `Term`) as a local shell's, with no extra
parsing. OSC 52 is off for a remote grid (`Osc52::Disabled`), so another machine's output can neither write nor read
this machine's clipboard. Local panes ignore clipboard events too. Links are found in the shown text, never in a hidden
OSC 8 target.

`Terminal::remote` is the same grid as a local terminal, fed by a `RemoteFeed` instead of alacritty's PTY loop, and
its typing, resizes and close come out as `RemoteInput` for `workspace/terminal_remote.rs` to send. Input waits until
the open is answered, so the first resize isn't lost. A paste goes in 64 KiB chunks, each sent once the one before was
taken; the first refusal stops it and the pane says some input didn't reach the shell. An open that fails or times out
here sends a close, so a shell that started there late ends at once. A synchronized update (`ESC[?2026h`) that never
ends is drawn once its deadline passes, and at once when the pane ends. Add to prompt goes to the pane's own remote
thread. The pane reaches the machine's client through a weak link: it never keeps a connection up, and a machine turned
off ends its panes. `RemoteEnv` routes output by id
(`environment_terminals.rs`). A refusal ends the pane with that machine's words (which scope to turn on), and a lost
connection ends every one of that machine's panes with "the connection to <machine> was lost, so this terminal ended
there": the shells are gone there, so a reconnect can't re-attach them. The tab shows **On <machine>** (its dot the
connection) instead of an account, is never saved for a restart, shows only with its own thread, and closes with
that thread's page.

An open sent just before a drop can go out on the next connection after its pane ended there; the pane's task closes
that shell as soon as the open answers, so it never runs unseen or holds a slot of the device's cap.

## Not yet

- A Windows machine can't serve terminals (`RawPty` has no ConPTY reader yet); it refuses with a message, pinned by
  the Windows-only `skyelab-terminal` test `raw_pty_windows.rs` (the daemon's `terminals` tests are unix-only, since a
  Windows machine opens none).
- Re-attaching after a reconnect (T3 keeps a history buffer): the serving machine kills the shells when the connection
  ends, by design here.
- Scripts on another machine's thread run from the palette (`RunRemoteScript`, which no key can be bound to: script
  ids are each machine's own). The details card isn't drawn for a remote thread; its script list is still fed from that
  machine's project rows (never this machine's store under a remote id) and Run goes through `RunRemoteScript`.
- Closing a remote tab never asks first (there is no process probe across machines), and a remote pane's path links and
  Add to prompt do nothing.
