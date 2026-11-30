# SkyeLab user guide: using SkyeLab from another app

Part of the [user guide](user-guide.md).

An agent running outside SkyeLab on this Mac (Claude Code in a terminal, Codex, another editor) can start SkyeLab
threads, send to them, read and wait on them, and stop them, through SkyeLab's MCP server. Each connection acts for
**one account**, only in projects bound to it, and you allow it in SkyeLab before it can do anything.

## Connect an app

1. Open **Settings → Connected apps → Connect an app** (or the command palette's **Use In Another App**).
2. Pick the **App** (Claude Code, Codex or Other) and the **Account** it may use. Claude Code is offered only your
   Claude accounts and Codex only your Codex accounts (Other, any account); an account whose sign-in check said it
   is signed out reads **· Not signed in** (you can still pick it and sign in later). Changing the app clears the
   account you picked. Click **Connect**.
3. Copy the command it shows and run it in a terminal. For Claude Code that is
   `claude mcp add -s user skyelab-<account> -- <SkyeLab binary> mcp --client <id>`; for Codex,
   `codex mcp add skyelab-<account> -- …`; for Other, a JSON server entry. It holds no secret: SkyeLab keeps the
   app's token in its own private data folder.
4. Start the app. When it first connects, SkyeLab asks **Allow Claude Code to use SkyeLab?**, naming the app, what it
   says it is, and the account. **Allow** works after a second (so a stray keystroke can't approve). Until you allow
   it, every call the app makes answers that it is waiting for you. Closing the dialog leaves it waiting; allow it
   later in Settings → Connected apps.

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

**Settings → Connected apps** lists each app with its account and Allowed or Waiting. **Revoke** (or **Deny** for a
waiting one) removes it at once: its open connection is cut, calls already queued do nothing, and its token is
deleted. The app's next call says it was revoked. Removing an account also removes its apps.

## Give the agent the skill

SkyeLab's repo ships a skill that teaches an agent the loop (start, wait, read, stop) and the account rule:
`skills/skyelab/SKILL.md`. Copy the `skills/skyelab` folder into the agent's skills folder (for Claude Code,
`~/.claude/skills/skyelab/`).

## Limits

- Local only: the app must run on this Mac, as you. Nothing listens on a network port.
- Anything running as you can use a connection you made, and approval binds to the connection, not to a program.
  See [security.md](security-outside-apps.md).
- A thread's text, including what you type into it in SkyeLab, can be read by the app that started it.
