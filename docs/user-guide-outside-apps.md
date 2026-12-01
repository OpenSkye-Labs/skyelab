# SkyeLab user guide: using SkyeLab from another app

Part of the [user guide](user-guide.md).

An agent running outside SkyeLab on this Mac (Claude Code in a terminal, Codex, another editor) can start SkyeLab
threads, send to them, read and wait on them, and stop them, through SkyeLab's MCP server. Each connection acts for
**one account**, only in projects bound to it, and you allow it in SkyeLab before it can do anything.

## Connect an app

1. Open **Settings → Connected apps → Connect an app** (or the command palette's **Use In Another App**).
2. Pick the **App** (Claude Code, Codex, Other, or Terminal (skyelab CLI): see below) and the **Account** it may use. Claude Code is offered only your
   Claude accounts and Codex only your Codex accounts (Other, any account); an account whose sign-in check said it
   is signed out reads **· Not signed in** (you can still pick it and sign in later). Changing the app clears the
   account you picked. Click **Connect**.
3. Copy the command it shows and run it in a terminal. For Claude Code that is
   `claude mcp add -s user skyelab-<account> -- <SkyeLab binary> mcp --client <id>`; for Codex,
   `codex mcp add skyelab-<account> -- …`; for Other, a JSON server entry. It holds no secret: SkyeLab keeps the
   app's token in its own private data folder.
4. Start the app. When it first connects, SkyeLab asks **Allow Claude Code to use SkyeLab?**, naming the app, what it
   says it is, and the account. **Allow** works after a second (so a stray keystroke can't approve). Until you allow
   it, every call the app makes answers that it is waiting for you. If the Connect dialog is still open, it asks
   there instead: its status line goes from **Not connected yet** to **Waiting for your approval**, with **Deny** and
   **Allow** at the bottom, then **Allowed**. Closing the dialog leaves it waiting; allow it later in Settings →
   Connected apps, whose rows follow the same states as they change.

Only allow an app you just connected yourself. An app SkyeLab didn't make a connection for can't ask at all.

## What a connected app can do

`list_projects`, `list_threads`, `start_thread`, `thread_status`, `read_thread`, `send_message`, `wait_thread`
(it answers within 45 s; the agent calls it again), `interrupt_thread` and `stop_thread`.

- It sees only projects bound to its account now, and starts threads there under that account, with the same checks
  as a thread you start. An unbound folder is refused; SkyeLab never picks an account.
- It reaches only the threads it started. They run in **Ask** mode (or Plan, when the project defaults to it), never
  Full access, so their permission requests wait for you in SkyeLab. Their header says
  **Started by Claude Code (outside app)**, and their sidebar row gets the unread dot.
- If you switch one of its threads to any mode looser than Ask or Plan (Accept edits, Full access), the app can no
  longer send to it.
- It can't use the browser, devices, visual replies or your other machines, and neither can the threads it starts.
- At most 4 of its threads work at once, and 8 across all connected apps.

## Revoke

**Settings → Connected apps** lists each app with its account and **Not connected yet** (no call since SkyeLab started),
**Waiting** (it called and waits for you) or **Allowed**. **Revoke** (or **Deny** for a
waiting one) removes it at once: its open connection is cut, calls already queued do nothing, and its token is
deleted. The app's next call says it was revoked. Removing an account also removes its apps.

## Use SkyeLab from a terminal or script

The `skyelab` command line does the same from a shell. It is one more connected app, so it follows every rule above.

1. In **Settings → Connected apps → Connect an app**, pick **Terminal (skyelab CLI)** and the account (any provider).
   Click **Connect**, then run the command it shows (**Copy the command** copies it): `<SkyeLab binary> project list --account <account>`. On macOS
   the binary is `/Applications/SkyeLab.app/Contents/MacOS/skyelab`; add an alias (`alias skyelab=…`) to type less.
2. The Connect dialog (or, once it is closed, a prompt) asks you to allow **Terminal (skyelab CLI)**. Allow it and
   run the command again.

```sh
skyelab project list                              # projects of this account
skyelab thread start --project 3 "fix the flaky test"   # prints the new thread's id
echo "long prompt" | skyelab thread start -       # - reads the prompt from stdin
skyelab thread wait 12 --timeout 600              # until its turn ends
skyelab thread show 12 --follow                   # print its text as it arrives
skyelab thread send 12 "now add a test"
skyelab thread list --json                        # the threads you started, as JSON
skyelab thread stop 12
```

- `skyelab --help` (or `-h`, or `skyelab help`) prints the commands; `skyelab thread start --help` (or
  `skyelab help thread start`) prints one. Help never reaches SkyeLab, running or not.
- `skyelab --version` (or `-V`, or `skyelab version`) prints the version and exits, without starting or asking SkyeLab.
- **Which account:** `--account <id>` picks that account's CLI connection. Without it, the folder you are in decides
  (its bound account's connection); in an unbound folder the CLI uses your only CLI connection, and asks for
  `--account` when there are several.
- **Which project:** `--project <id>`, or a folder (`--project ~/code/app`); without it, the project holding the
  current folder. A folder that isn't bound to the connection's account, or isn't in one of its projects, is refused.
- `--timeout` takes seconds (up to 30 days); without it `wait` and `show --follow` wait until the turn ends.
- `--json` prints SkyeLab's answer as one line of JSON (keys sorted); `show --follow --json` prints one line per chunk.
  Text from threads is printed with terminal control characters replaced, so a reply can't take over your terminal.
- A prompt given as an argument shows up in `ps` and your shell history: use `-` and stdin for anything private.
- **Exit codes:** 0 ok, 1 failed (for `wait` and `show --follow`: the turn ended in an error), 2 wrong usage, 3 waiting for your approval
  in SkyeLab, 4 not connected (no CLI connection for that account, or it was revoked), 5 SkyeLab isn't running,
  6 refused by SkyeLab (an unbound folder, another account's project, a thread this connection didn't start), 7 timed
  out (`wait` or `show --follow` with `--timeout`).
- **Windows:** release builds of SkyeLab are windowed apps, so from cmd or PowerShell the CLI's output and exit code
  don't reach the console (redirecting to a file shows the output). A console `skyelab-cli.exe` is planned (#115).
  macOS and Linux are fine.

## Give the agent the skill

SkyeLab's repo ships a skill that teaches an agent the loop (start, wait, read, stop) and the account rule:
`skills/skyelab/SKILL.md`. Copy the `skills/skyelab` folder into the agent's skills folder (for Claude Code,
`~/.claude/skills/skyelab/`).

## Limits

- Local only: the app must run on this Mac, as you. Nothing listens on a network port.
- Anything running as you can use a connection you made, and approval binds to the connection, not to a program.
  See [security.md](security-outside-apps.md).
- A thread's text, including what you type into it in SkyeLab, can be read by the app that started it.
