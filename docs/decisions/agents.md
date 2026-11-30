# Decisions: Agents

Part of [decisions.md](../decisions.md). How agent processes launch: env, settings, permissions, providers, output.
Each entry is dated; newest at the bottom.

- **Agent env:** parent env is cleared, then an allowlist passes through. Network and session plumbing (proxy, CA certs,
  TZ, XDG) passes. Anything that can pick an account, provider or base URL does not. (2026-11-23)
- **Project settings:** agents launch with `--setting-sources user --strict-mcp-config`, so a cloned repo's
  `.claude/settings*.json` and `.mcp.json` can't redirect credentials or run hooks. (2026-11-23; agent turns dropped
  `--strict-mcp-config` on 2026-11-26, see "claude.ai connectors load in agent turns" below)
- **Codex provider:** `codex app-server` under `CODEX_HOME`, the folder's account picks the provider. Protocol,
  event mapping, hardening and limits: [codex.md](../codex.md). (2026-11-23)
- **One env allowlist** (`skyelab_core::env`) for agents, project terminals and every git/gh call SkyeLab runs. A
  terminal gets the agent list plus harmless shell vars (`EDITOR`, `PAGER`, colours, display, tool homes such as
  `CARGO_HOME`) and keeps relative PATH entries; no credential, provider or base-URL var (`ANTHROPIC_*`,
  `CLAUDE_CODE_*`, `OPENAI_*`, `CODEX_*`, `GH_*`/`GITHUB_TOKEN`, `AWS_*`, `GOOGLE_*`, `CLOUD_ML_*`, `GIT_*`) is ever in
  it. A terminal always names both provider homes: the bound account's, and an empty private dir under
  `<data dir>/skyelab/unbound` for the other one (and for `GH_CONFIG_DIR` when the folder is unbound), so the CLI
  asks to log in rather than using the default account. Those dirs are per account (`unbound/account-<hex id>/`),
  and one more set for unbound folders, so a login made in one account's terminal never answers in another's;
  agents never use them. git's https credentials come only from the account's gh (no helper without one), as for
  agents. Limit: a login shell's rc files may export credentials again. (2026-11-23)
- **Agent git credentials and ssh:** agents get `GIT_CONFIG_COUNT`/`KEY_n`/`VALUE_n` that reset `credential.helper`
  and add `gh auth git-credential` (under the account's `GH_CONFIG_DIR`; no helper at all without one, so nothing
  answers), and clear `http.extraHeader`, generically and for every URL-scoped `http.<url>.extraHeader` git config
  holds at launch. `SSH_AUTH_SOCK` no longer reaches agents, and `core.sshCommand` fails with a message: an ssh key
  isn't bound to any account, so an ssh push would land as whoever owns the key. An account opts in with
  `ssh_agent = true` (accounts.toml only, not the form). Terminals keep `SSH_AUTH_SOCK`: a terminal is the user's own
  shell, so their ssh keys are theirs to use there; https pushes from it still go through the account's gh when it
  has one. This stops accidents, not a hostile agent, which can still read `~/.ssh` (HOME passes). (2026-11-23)
- **Accounts as saved, for every action.** Agent launches, terminals and the Changes tab's Commit, Push and Open PR
  read accounts.toml when they act (an unreadable file binds nothing), not the window's copy. The launch re-check
  compares the login (`Account::same_login`: id, provider, config dir, gh dir, ssh), not the label. (2026-11-23)
- **Repo instructions still load:** checked against the real CLI (2.1.330), `--setting-sources user --strict-mcp-config`
  still reads the project's `CLAUDE.md`, so blocking project *settings* does not drop project *instructions*. (2026-11-23)
- **Agent permissions through the host.** Claude runs with `--permission-prompt-tool stdio` (the Agent SDK's switch),
  so every permission ask reaches SkyeLab as a stream-json `can_use_tool` control request and the CLI waits for our
  `control_response`; a `control_cancel_request` withdraws it. We picked this over `--permission-prompt-tool` with
  our own MCP server because the ask, its answer and its withdrawal stay on the session's own pipes, ordered with
  its events, and no token or socket is involved. "Allow for this thread" sends only the CLI's own
  `addRules` allow suggestions with every destination forced to `session` (suggestions that change the mode, add
  directories or replace rules are dropped); with none, a rule for that exact command, or for the tool when it has no
  command. Nothing is written to the project's or the user's settings; it lasts while that process runs. Ask ids are
  a per-process nonce plus the provider's id, and every ask still open when stdout ends is withdrawn, so a stored ask
  never answers a later process's request. Codex's command and
  file-change approvals go through the same `Event::Permission`, answered `accept` / `acceptForSession` /
  `decline`. Asks and answers are stored as thread events (`Permission`, `PermissionResolved`), so remote viewers see
  them through the pushes they already get, and answer with `answer_permission` (protocol 1.3), served only after
  hello from an approved device. The answer's reply waits for the session's own check (the id must still be open).
  Modes: Ask (`--permission-mode default`, always named so an account's `defaultMode` setting can't loosen it;
  2.1.330 accepts `default` though `--help` lists `manual`; Codex `untrusted`), Plan (`plan`; Codex read-only), Accept
  edits (`acceptEdits`; Codex `untrusted`, since workspace-write already lets it edit), Full access (`bypassPermissions` + `--allow-dangerously-skip-permissions`; Codex `never` +
  `danger-full-access`), behind a confirm. Limits: checked against claude 2.1.330's `--help` and binary only (the
  control protocol isn't in `--help`); a running Claude session takes Full access only if it started in it, so
  `Session::set_mode` refuses that switch and the choice applies at the next start; `AskUserQuestion` has no answer UI. (2026-11-23)
- **Agent stderr is captured.** The agent's stderr is a third streaming pipe (still copied to the app's stderr); a
  thread keeps its newest 64 KiB per session. Nothing waits on its EOF. After a failed turn, or a nonzero exit that
  wasn't a Stop, what is new is stored as an `Event::Stderr` row and shown as a collapsed **Agent output** row.
  (2026-11-23)
- **A turn's cost is its growth over Claude's running total.** Claude's `result.total_cost_usd` (and `modelUsage`) is a
  running total for the process, and since Claude Code 2.1.277 a resumed session starts from the session's restored
  total; `usage` is the turn's own (main loop only, no subagents). Evidence: the Agent SDK cost-tracking docs ("Track
  costs in streaming input mode": `usage` "covers only that turn", the totals "carry the running total for the whole
  call so far, plus any spend restored when the call resumed a session"), and T3 Code's recorded `multi_turn`
  transcript, where turn 2's $0.0154371 is turn 1's $0.01171425 plus turn 2's own usage priced at $0.00372285.
  `skyelab_agent::turn_cost` takes the growth over the thread's previous non-zero total; a total that dropped (an older
  CLI's resume, a fresh session) counts whole; zero (an aborted turn, a crash) counts nothing and is no baseline. An
  imported turn recorded no cost, so after one the baseline is unknown and the next turn counts nothing: a resumed
  imported session's first total includes its spend from before the import. It never overstates, and undercounts in
  three cases: that first turn after an import; a fork's or a session-gone rerun's first turn (a fresh session, still
  diffed against the copied or earlier total) when it spends more than that total; and an older CLI's resumed first
  turn that exceeds the old total. The timeline
  divider and the store trigger (migration 17, which also recomputed stored `turn_usage` rows, from the events or, for
  a purged thread, from the stored totals) apply the same rule. Codex's `thread/tokenUsage/updated` `total` is
  thread-wide and `last` the newest model call, so a turn is its `total` growth, based at `total - last` when the
  process has no earlier reading (a resumed thread). Stored Codex rows can't be checked (only the turn's difference was
  kept), so they are left as they are. (2026-11-24)
- **The account's own MCP servers load; the repo's never do.** Claude: SkyeLab keeps `--strict-mcp-config` (so a
  repo's `.mcp.json` stays out) and copies the top-level `mcpServers` of the bound account's
  `$CLAUDE_CONFIG_DIR/.claude.json` (Claude Code's user scope) into the `--mcp-config` file next to its own server, after
  the folder was re-checked against the account. Per-folder `projects.*.mcpServers` (local scope) are left out too:
  they are keyed by a path the repo doesn't choose, but they are still per-folder config we don't need. A server whose
  name starts with `skyelab` once Claude normalizes it (any case; `skyelab__x` included, as its tools would read as
  `mcp__skyelab__…`) is skipped with a warning, so SkyeLab's server and its pre-allowed `mcp__skyelab` tools can't be
  replaced or borrowed; the account's servers are not pre-allowed and ask like any tool. Whether Claude's
  `mcp__skyelab` rule would match `skyelab__x`'s tools is unverified; the prefix rule makes it moot. A file that doesn't parse starts the agent with only
  SkyeLab's server and a warning row. Claude Code connects no plugin MCP servers under `--strict-mcp-config` (checked
  on 2.1.331: the init line lists only `--mcp-config` servers), so SkyeLab adds them itself the way Claude would:
  each plugin set `true` in the account's `settings.json` `enabledPlugins`, at its `scope: "user"` `installPath` in
  `plugins/installed_plugins.json` (project and local installs are a repo's choice and stay out); its servers from
  `plugin.json` `mcpServers` (a path, a list of paths or inline) or else the root `.mcp.json`; named
  `plugin:<plugin>:<server>` (Claude accepts that name in `--mcp-config`, and the tool names match what users know);
  `${CLAUDE_PLUGIN_ROOT}` and `${CLAUDE_PLUGIN_DATA}` (`<config>/plugins/data/<plugin>-<marketplace>`) filled in.
  `installPath` may point into another config dir (a copied `installed_plugins.json`); Claude follows it and runs that
  plugin's skills and hooks from there, so we do too, reading only the plugin's files, but only from a `plugins/cache`
  folder (where Claude installs every plugin): a path elsewhere could be a checkout an agent writes. A plugin's server
  files must stay inside it (no `../`, no absolute path: one could name a repo's `.mcp.json`), and a file its manifest
  names must exist. A plugin that breaks any of this, or whose server isn't an object, is left out with a warning; the
  others load. A user-scope server keeps a name a plugin also uses; two plugins with one server name keep the first. Codex reads `CODEX_HOME/config.toml` itself; SkyeLab now sends its server as the one dotted override key
  `mcp_servers.skyelab` (as T3 does), because a whole `mcp_servers` table replaces the account's list. Not checked
  against a real Codex. The MCP servers start with the agent's env (the allowlist plus the account's own vars) plus
  whatever `env` the account's config gives them. (2026-11-24)
- **Restart agent session ends the process, it doesn't start one.** Like T3's: the palette command stops the agent
  (asking first when a turn is running), and the next send resumes the same session in a new process, which reads the
  account's MCP servers, skills and plugins again. It counts as an ended agent everywhere else too: an orchestrating
  parent's `send_message` and a remote send are refused, as after Stop. While the agent is still starting there is
  nothing to restart (it already reads the config as it is). (2026-11-24)
- **Usage limits are asked of the account's CLI, never read with its token.** Between turns the Usage page and the
  details card showed only what agents reported mid-turn. T3 refreshes limits on its provider health probe (every 5
  minutes by default): for Claude, the Agent SDK's `get_usage` control request (`usage_EXPERIMENTAL_…` in the SDK)
  to a short-lived CLI; for Codex, the app-server's `account/rateLimits/read`. Its direct calls to
  `api.anthropic.com/api/oauth/usage` and `chatgpt.com/backend-api/wham/usage` happen only through an opt-in
  CLIProxyAPI hub that holds the tokens itself. SkyeLab does the CLI path. Reading the token ourselves was rejected: on
  macOS Claude Code's login is in a keychain item that the `claude` binary created, so another app reading it prompts
  the user; the endpoint is undocumented; and SkyeLab would then hold a credential. Instead,
  `skyelab_agent::usage_limits` starts the account's own CLI like `login_status` does (`env_clear`, the agent
  allowlist, the account's `launch_env` only, the temp dir as cwd, so never another account's or the app user's
  login): `claude -p --input-format stream-json --output-format stream-json --verbose --setting-sources ""
  --strict-mcp-config` sent `{"subtype":"get_usage","skip_behaviors":true}` (no hooks, MCP servers or session file;
  checked on 2.1.332, which answers without `initialize`), or `codex app-server` sent `initialize`, `initialized`
  and `account/rateLimits/read` (stdin stays open: on EOF Codex exits without answering; checked on 0.172.0). The
  CLI makes the HTTP call with its own login, so SkyeLab adds no HTTP client and no credential handling. Each call has
  a 20 s deadline; the child is killed after it. Polling (`workspace/usage_poll.rs`) runs only while Settings → Usage
  or the details card is shown, on a local workspace: each account every 5 minutes, an hour when it has no limits to
  read (signed out, an API key, `rate_limits_available: false`, Codex's "authentication required"), and after a
  failure (a timeout, an error answer, or Claude's empty `rate_limits`, which is how its own read failing or being
  rate limited shows) doubling from 5 minutes up to an hour. Only numbers are stored: `RateLimit` events (window,
  used 0–1, reset time) written to `usage_readings` with `Store::record_usage`, so the page and card read them as
  before and the passive source stays. A Claude poll writes no limited summary (overage isn't in the answer), so
  "Limited" still comes from a turn; Codex's summary comes from its own `rateLimitReachedType`. A failed refresh shows
  on the Usage page as "Couldn't refresh limits: <reason>" in SkyeLab's own words, never the CLI's text, and the last
  readings stay with their age. The debug log gets the spawn's program and redacted args only, as for every child.
  Risk: `get_usage` is marked experimental in the SDK; if a CLI drops it, the poll fails visibly and the passive
  readings still show. (2026-11-25)
- **claude.ai connectors load in agent turns.** The user wants the connectors of their claude.ai account (Slack,
  Notion, …) in SkyeLab's Claude threads, as T3 Code has them (its real turns use `settingSources` user/project/local
  with no strict mode; only its health probes and text generation go strict with `ENABLE_CLAUDEAI_MCP_SERVERS=false`).
  Under `--strict-mcp-config` none load: a real run on 2026-11-25 saw 27 connectors on one account without it (4
  connected) and none with it. So a Claude agent turn that has SkyeLab's grant now launches with `--setting-sources user`
  and no `--strict-mcp-config`. Checked on claude 2.1.332 with a throwaway `CLAUDE_CONFIG_DIR`: the init line then lists
  the account's user-scope servers and the `--mcp-config` ones, and still not the repo's `.mcp.json` (even with
  `enableAllProjectMcpServers: true` in the user's settings) nor a folder's local-scope servers; a user server named
  exactly `skyelab` is replaced by ours (`--mcp-config` wins the name). The name-collision protection stays: SkyeLab
  still reads the account's `.claude.json` and passes every user-scope name that would read as SkyeLab's (other than
  exactly `skyelab`; denying that one refuses ours too) as `--settings '{"deniedMcpServers":[{"serverName":…}]}'`,
  which 2.1.332 honours (case-sensitive) under `--setting-sources user`, and the thread still says what it left out.
  When that file can't be read, or there is no grant (a side chat), the launch stays strict as before, since we can't
  tell which names Claude would load. The account's servers and plugin servers are still copied into the grant file
  (so a strict launch keeps them); Claude now also loads the account's enabled plugins itself, so the plugin path checks
  above no longer keep a plugin's servers out of a non-strict launch. Every connector and server is the bound
  account's only: Claude reads them through that account's `CLAUDE_CONFIG_DIR` (the launch env is the allowlist plus
  `launch_env`), never another account's or the app user's default. Their tools are not pre-allowed and ask like any
  tool. Background calls (title, commit and PR text, the usage poll, the login check) stay strict and set
  `ENABLE_CLAUDEAI_MCP_SERVERS=false`. Claude reports a connector the account never connected as `needs-auth` with
  source `claudeai`; SkyeLab maps it to `not-connected` ("Not connected", muted, no Sign in: `claude mcp login` can't
  connect it; T3 skips those in its sign-in handling too). (2026-11-26)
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
  with `disableAllHooks`, and Codex and Cursor, whose own safe-command lists have no hook. Title, commit and PR helper
  calls pass `disableAllHooks` as before and don't run tools. (2026-11-30)
