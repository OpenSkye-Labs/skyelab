# Security: apps outside SkyeLab

Part of [security.md](security.md). How `skyelab mcp` connections and the `skyelab thread …` CLI are checked: the
**Apps outside SkyeLab**
entry there and [orchestration.md](orchestration.md#outside-apps).

## Checks

- It talks only to SkyeLab's private socket (0700 dir) or user-only named pipe; nothing listens on a port.
- The user makes each client in SkyeLab for one account and allows its first connection. `settings.toml` keeps the
  SHA-256 of its token; the token sits in a 0600 file in SkyeLab's private data dir that only the bridge reads (never a
  command line, shell history or the other app's config).
- The server proves it keeps that hash (HMAC of the bridge's nonce) before the bridge sends the token, so a process
  squatting a freed socket path or pipe name learns nothing.
- Every call re-checks the client, the folder's binding and that the thread is one this client started; Revoke cuts
  its connections and stops queued starts.
- In-app agents never load an account MCP server that runs `skyelab mcp` (Claude drops it, Codex gets it disabled, or
  the launch is refused when Codex can't name it).

- The CLI is one more client kind ("Terminal (skyelab CLI)") over the same handshake and tools. It reads its client
  from `settings.toml` (only `kind = "cli"` entries with a valid id; `--account`, else the folder's bound account,
  never a guess between accounts) and its token from the same 0600 file, never from argv or env. It creates nothing in
  SkyeLab's dirs, never writes to the debug log, reads stdin only for an explicit `-` (at most 100,000 chars), and
  turns every terminal control and bidi override in what it prints (thread text, titles, project names, errors) into
  a stand-in, so an agent's reply can't write the clipboard (OSC 52), fake links or hide lines. Its debug-only
  `SKYELAB_CLI_DIRS` doesn't exist in release builds.
- An outside app can send to a thread only while it is in Ask or Plan; once the user picks a looser mode (Accept
  edits, Full access, or any added later) the thread is the user's.

## Known limits

The same list as the change that added them:

- **Same-user limit.** Anything running as this OS user can read the token file, run the bridge with the client id,
  or write `settings.toml` and add an approved client with a hash of its own. The socket is private to the user and
  local only, so a client id or token copied off the machine is useless. Approval and revoke add consent and a kill
  switch, not identity: approval binds to the client's token, not to a process, and `clientInfo` is what the app
  says about itself. docs/security.md says so.
- **An in-app agent on another account can use a client.** A Full-access in-app agent under `me` can read the token
  file and run `skyelab mcp --client <work client>` from its shell, then start threads under `work`. That same agent
  can already run `CLAUDE_CONFIG_DIR=<work's dir> claude` directly, so SkyeLab can't close this for a Full-access
  agent (same OS user); Ask-mode agents are asked before such a command, and Codex's sandbox can't read the data dir.
  docs/security.md names this exact path. The CLI makes it a documented one-liner (`skyelab thread start --account
  work …`): a prompt-injected Full-access agent that knows the skill can do it. Refusing peers that descend from a
  SkyeLab agent needs the peer pid, which has no safe API on macOS in our tree; an env marker the CLI checks would
  stop only naive use. Both are #116.
- **A client reaches every project of its account**, like an in-app agent does: a prompt injection in the repo the
  outside agent works in could start a thread in another project of that account and read its answer. Said in
  docs/security.md and the user guide; a per-client project list is a follow-up.
- `read_thread` returns the thread's whole text, including anything the user typed into that thread in SkyeLab.
- No cap on the total number of threads a client starts over time (only busy ones are capped).
- Windows: the CLI's end-to-end test runs on Windows CI over the named pipe. Release builds there are GUI-subsystem
  apps, so the CLI's output and exit code don't reach cmd or PowerShell; a script can't trust `&&` after it there
  until the console `skyelab-cli.exe` of #115.
- A prompt passed to the CLI as an argument shows in `ps` and shell history; the docs say to use `-` with stdin.
- Out of scope (follow-ups): tailnet exposure (needs device-key pairing like remote delegation), the `skyelab` CLI of
  #25 (now shipped), browser/device/html tools for outside clients, reading the user's other threads, multi-account clients, a
  per-client project list, an Install button for the skill, a per-call activity log, the connecting process's
  pid/executable on the approval dialog, a read-only level (useless while a client only reaches threads it started),
  events/webhooks.

## Also known (from review)

- A bridge that hangs up doesn't cancel the call it had in flight: a `wait_thread` runs to its 45 s limit, and a start
  or send already handed to the UI thread still runs, as for in-app callers.
- A follow-up queued behind a running turn, or an interrupt or stop queued before a rebind, is still delivered after
  a revoke, a rebind or a switch out of Ask or Plan, as in-app delegation's are.
- A local child whose outside-started parent thread was deleted no longer counts as outside-rooted (its parent link
  is gone), so its next session gets the full tool set.
- Reads (`list_projects`, `thread_status`, `read_thread`, `list_threads`) check against the app's copy of
  accounts.toml, refreshed when Settings saves it or the file changes, not a fresh read per call. Starts re-read it.
- In-app agents skip an account MCP server only when its command is the `skyelab` binary run with `mcp`; a wrapper
  (`env skyelab mcp …`, `sh -c "…"`) isn't recognized.
- A bridge started before SkyeLab answers "SkyeLab isn't running" until the MCP server is restarted; it doesn't
  reconnect.
- A retried `start_thread` with the same `request_id` after its project was rebound answers with the thread it
  already started (which the client then can't reach).
- Unverified against the real Claude Code: whether `deniedMcpServers` matches a plugin server by its
  `plugin:<plugin>:<server>` name, and whether a local-scope (`projects.*`) entry loads under `--setting-sources user`.

