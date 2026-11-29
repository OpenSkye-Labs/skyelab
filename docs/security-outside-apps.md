# Security: apps outside SkyeLab

Part of [security.md](security.md). How `skyelab mcp` connections are checked: the **Apps outside SkyeLab**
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
  docs/security.md names this exact path. Refusing peers that descend from a SkyeLab agent needs the peer pid, which
  has no safe API on macOS in our tree; a follow-up.
- **A client reaches every project of its account**, like an in-app agent does: a prompt injection in the repo the
  outside agent works in could start a thread in another project of that account and read its answer. Said in
  docs/security.md and the user guide; a per-client project list is a follow-up.
- `read_thread` returns the thread's whole text, including anything the user typed into that thread in SkyeLab.
- No cap on the total number of threads a client starts over time (only busy ones are capped).
- Windows: compile-checked only; the discovery and proof code is shared, and the pipe path reuses the tested
  transport.
- Out of scope (follow-ups): tailnet exposure (needs device-key pairing like remote delegation), the `skyelab` CLI of
  #25, browser/device/html tools for outside clients, reading the user's other threads, multi-account clients, a
  per-client project list, an Install button for the skill, a per-call activity log, the connecting process's
  pid/executable on the approval dialog, a read-only level (useless while a client only reaches threads it started),
  events/webhooks.
