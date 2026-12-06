# User guide: accounts

[Back to the user guide](user-guide.md)

## Accounts and bindings

Each thread runs on its own account: a Claude Code account, an OpenAI Codex account, a Cursor account, or an
Antigravity account. A folder's binding is its project's default account, the one new threads there take. A project
can also turn accounts off, and an account turned off there never runs there.

### First-run onboarding

On a fresh install (no accounts or no projects), onboarding opens in place of the Welcome page, one page per step,
with progress dots on top. Opening it hides the terminal drawer and the right panel, so nothing covers it. **Return** or **Space** goes to the next page and **Esc** to the one before, while no field
or button has the keyboard; **Back** and **Skip** do the same with the mouse. **Skip** or **Start building** on the last
page saves `onboarded = true` in `settings.toml`, so it never opens by itself again. Run **Open Onboarding** from the
command palette to go through it again. Back, Continue and Skip stay at the bottom of the window on every page; a
page taller than the window scrolls above them, and each page opens at its top. Pages slide in and lists fade up; with macOS **Reduce motion** on (read at
launch), they appear without moving.

1. **Welcome**: the one idea, a folder bound to an account.
2. **Theme**: the five theme families and System / Light / Dark. The whole app changes as you click (a miniature shows
   it too), and the choice is saved like Settings → Appearance.
3. **Agents & accounts**:

- **Agents** lists Claude Code, Codex, Cursor, Antigravity and the GitHub CLI, found on your `PATH` the same way threads
  find them (Cursor checks `cursor-agent`, then `agent`; Antigravity checks `agy`, then `antigravity-acp`), with the
  version each reports. "Not found" means a thread can't start on that provider yet. While **Check for updates** is on, SkyeLab
  also asks the npm registry for Claude Code and Codex's latest releases and shows **2.2.0 available** beside an older one. Update
  it the way you installed it; SkyeLab never installs anything.
- **Accounts** offers each `~/.claude`, `~/.claude-*`, `~/.codex`, `~/.codex-*`, `~/.cursor`, `~/.cursor-*`,
  `~/.antigravity` and `~/.antigravity-*` folder that looks like a login
  (it holds `settings.json`, `.claude.json` or `projects/`; for Codex `config.toml`, `sessions/` or `history.jsonl`;
  for Cursor `cli-config.json`, `chats/` or `mcp.json`; for Antigravity `antigravity-acp/` or `settings.json`).
  To find accounts SkyeLab only checks that those names exist; it never opens a login or token file. (Import
  projects, below, reads the session history of accounts you added.) Tick the
  ones you want, edit a label if you like, and click **Add account**. Nothing is saved before that click. Folders
  already added are not offered again.
  Each added account shows whether it is signed in, with **Log in** (a terminal in that account's folder) while it
  isn't. **Add account…** opens Settings → Providers.

4. **Import projects** lists the folders the added accounts' agents worked in, read from each account's own history
   (`projects/` for Claude, `sessions/` for Codex; a folder another account's history names is never read through a
   link). Folders that are already projects or no longer exist are left out. They are grouped by repository (the
   origin URL), plain folders last. Nothing is ticked for you: tick each folder you want.
   Each row shows the account it will be bound to: the one whose history has the most sessions there. Click it to
   pick another; a pick ticks the row. A temp folder, `/opt`, `/srv`, your home folder (or one above it), another user's
   home, a volume or mount root, or a folder that holds another listed folder or a bound one gets no account until you
   pick one. A folder that already runs on an account (its own or a parent's binding) shows that account with a
   lock. **Import N projects** binds each ticked folder to its shown account and adds it; nothing is bound before.
5. **Done** lists the keys to start with.

### Add an account

1. Open Settings (<kbd>⌘,</kbd>) → **Providers** and click **+** beside the heading (or **Add account** at the
   end of the list). The **Add provider account** dialog takes three steps: pick **Claude**, **Codex**, **Cursor** or
   **Antigravity**; give it a name (`Work`; the id is made from it unless you type one: lowercase letters, digits
   and single dashes, not starting or ending with a dash, and not one another account has, or **Next** says why it can't go on); then its config folder
   (`/Users/you/.claude-work`, or **Choose…**; left empty it is `~/.claude-<id>`, `~/.codex-<id>`,
   `~/.cursor-<id>` or `~/.antigravity-<id>`) and an optional GitHub folder. **Back** keeps what you typed.
   **Add account** saves it; **Add and log in** saves it and opens its login terminal. Esc closes the dialog and
   saves nothing. Two accounts never share a config folder: adding or editing one onto a folder another account
   already uses is refused, since it would be one login under two names.

   Providers lists your accounts on the left (each with its provider mark in the account's color, its name and
   whether it is signed in) and shows the selected one on the right: its sign-in with **Log in**, its config folder
   (with a copy button), its GitHub folder, **Edit** (the form, in place; **Save** or Esc) and **Remove**. Up and
   Down move through the list; Return goes to **Log in**, or to the form's **Name** while that account is
   being edited. In a narrow window the list sits above the account.
2. Press **Log in** on its account. For Claude that opens a terminal tab running `claude auth login` with
   `CLAUDE_CONFIG_DIR` set to the account's folder (and its GitHub folder as `GH_CONFIG_DIR`, when it has one), so
   the login lands in that folder and nowhere else. SkyeLab creates the folder first, private to you, and never sees
   the token. Signing in from a shell works too: `CLAUDE_CONFIG_DIR=~/.claude-work claude auth login`.

Each account says whether it is signed in: **Signed in as you@example.com**, **Not signed in** (and
**Log in** turns blue), **claude not found** (or codex, cursor-agent) when the CLI isn't on the PATH SkyeLab searched
(hover it for that PATH), or **Couldn't check sign-in** when the CLI couldn't answer (hover it for why). On a signed-in account the button reads **Log in again**: it signs
the account in afresh, for example as another user. Opened from the Dock,
Finder or a desktop launcher, SkyeLab reads PATH and a few setup variables from your login shell at startup (as a
terminal would), so CLIs in `~/.local/bin`, Homebrew or npm folders are found. SkyeLab asks the
account's own CLI with only that account's folder (`claude auth status`, `codex login status`, `cursor-agent status`, or an Antigravity ACP `session/new` probe), never reads a token,
and asks again once a Log in terminal ends, or when Settings opens a minute or more later. An account with a GitHub folder
also shows its GitHub login, as **Source control** does. The setup page shows the same on its account cards, with
**Log in** on one that is signed out.

For a Codex account the config folder is its `CODEX_HOME` (for example `/Users/you/.codex-work`). Its **Log in** runs
`codex login` with `CODEX_HOME` set to that folder, created the same way. For a Cursor account the config folder is its
`CURSOR_CONFIG_DIR` (for example `/Users/you/.cursor-work`), and **Log in** runs `cursor-agent login` with
`CURSOR_CONFIG_DIR` set to that folder (note: on macOS, `cursor-agent` may still store or read OAuth credentials from
the shared OS keychain; see [docs/cursor.md](cursor.md)).

For an Antigravity account the config folder is its `GEMINI_HOME` (for example `/Users/you/.antigravity-work`). Its
**Log in** opens a terminal running `agy acp --gemini-dir <dir> --app-data-dir antigravity-acp --login` with
`GEMINI_HOME`, `AGY_ACP_FORCE_FILE_STORAGE=1`, `AGY_CLI_DISABLE_AUTO_UPDATE=true`, and `SSH_CONNECTION` set so Google
OAuth credentials stay inside that account's folder instead of the shared OS keyring. Antigravity threads speak the
Agent Client Protocol (ACP) over stdio and list available models and thinking levels directly from `agy acp`.

A config file written before Codex support has no `provider` key; those accounts are Claude. An account's provider is
fixed once added (its threads hold that provider's sessions); to switch, add a new account and re-bind the folder.

Codex threads run `codex app-server` in the `workspace-write` sandbox by default: Codex can edit files in the folder
but not outside it, and has no network for its commands. When it wants to run a command it doesn't trust or step
outside the sandbox, the thread asks you (see [Permissions](user-guide-permissions.md#permissions)). The repo's own `.codex/` config, hooks and rules never load; your account's own
`CODEX_HOME/config.toml` (MCP servers, model) does.

MCP servers you added to an account load in its threads, next to SkyeLab's own: for Claude, the user-scope servers
in that account's `.claude.json` (`claude mcp add --scope user`, run with that account's `CLAUDE_CONFIG_DIR`); for
Codex, the `mcp_servers` of its `config.toml`. Only the bound account's servers load, never another account's, and
never a repo's `.mcp.json` or a folder's local-scope servers, so a cloned repo can't add tools. Claude asks for
permission for their tools like any other tool; Codex follows its own approval setting for them (not yet tested
against the real Codex). A server whose name starts with `skyelab` is left out, with a note in the thread (SkyeLab's own server keeps that
name). If the account's
`.claude.json` can't be read, the thread starts without those servers and says why. The MCP servers of the account's
enabled Claude Code plugins load too (the plugins on in its `settings.json`, installed for the user, not per project),
named as Claude names them, such as `plugin:posthog:posthog`, and their tools ask like any other. A Claude account's
claude.ai connectors (the ones you connected on claude.ai, such as Slack or Notion) load in its threads too, and only
that account's; titles, commit messages and the usage check never load them. A plugin that can't be
read is left out with a note; so is a plugin server whose name one of your own servers already uses. After you add or change a server, run **Restart Agent
Session** in a thread to pick it up.

Accounts and bindings are saved in `accounts.toml` in the platform config folder:
`~/Library/Application Support/skyelab/` on macOS, `~/.config/skyelab/` on Linux, `%APPDATA%\skyelab\` on Windows
(`skyelab-dev` for a build from source, see [debugging.md](debugging.md#dev-builds-own-dirs)).

### Bind a folder

In Settings → **Folder bindings**, pick the account next to "Bind a folder to" and click **Choose folder…**. No
account is picked for you: the button reads **Pick an account** and Choose folder… stays off until you pick one. An
account whose sign-in check said it is signed out reads "· Not signed in" in the menu. Each
binding shows as folder → account. New threads under that folder now start on that account. A deeper binding wins over a
shallower one, so you can bind `~/work` to your work account and `~/work/oss-fork` to your personal one. Use **Test a
folder** to check which default account a path has. When it answers **No account** for an existing folder, **Bind to…**
next to the answer binds that exact path to the account you pick, so you don't have to find it again in the folder
dialog. It refuses if the path no longer leads to the folder you tested (a link pointed elsewhere since).

A row gets a note when a binding sits inside another binding of the same account (it is redundant: removing it changes
nothing), or when it decides the account for other projects than its own folder, or binds your whole home folder. The
notes never block anything; binding a parent such as `~/work` on purpose is fine. A folder bound to another account
inside a binding gets no note: that's an override.

**Remove binding** (the unlink button) removes it at once and shows **Removed binding for <folder>** with **Undo**.
Undo puts back the same binding in the same place, including the folder it was confirmed for, so a stale binding stays
stale. Undo is refused, and nothing changes, if the folder was bound again since, another binding now covers the same
folder, or its account was removed; the notice itself closes as soon as that happens, from wherever the folder was
bound again. Like
every notice with a button, it stays 10 seconds of the window being in front (longer while the pointer is on it),
then goes.

A bound folder that isn't a project yet shows under **Add project** → **Recent**, and adding it skips the account
question.

Each composer (a thread, a side chat, a new thread's draft, a delegated child) shows the account it runs on in its
footer, or **No account** in the warning color; a thread always shows its own account, even when the folder's
default is another. The header and the status bar no longer show the account, and this chip never shrinks to a dot or a few
letters. The status bar shows the folder. The Changes panel's ✨ buttons name the
account in their tooltip. To manage accounts, open Settings → Providers (<kbd>⌘,</kbd>). A new thread takes the
project's default account; in a folder with no default it takes the first account allowed there.

A thread keeps its account for good. Rebinding (or unbinding) its folder changes only the default for new threads:
existing threads keep running and resuming on their own account.

### Turn an account off for a project

To keep an account out of a project, add its id to `disabled` on the project's binding in `accounts.toml` (a Settings
control comes later):

```toml
[[binding]]
path = "/Users/me/work"
account = "claude-work"
disabled = ["claude-personal"]
```

Off lists add up: an account turned off for `~/work` is off in every folder inside it too. A binding's own default
can't be turned off. An account turned off for a folder never runs there: a send, resume, fork, side chat, title,
push or PR action, or delegated child under it is refused with "account 'claude-personal' is turned off for
<folder>". SkyeLab also refuses, and never picks another account, when a thread's account was removed from
`accounts.toml` or its login changed (config folder, GitHub folder, provider or ssh setting), when the folder's
binding is stale (re-confirm it, below), or when the folder can't be resolved. Each send checks `accounts.toml` as
saved at that moment, so an edit made outside SkyeLab counts too; if the file can't be read, the send waits with an
error and the agent keeps running.

### Stale bindings and Re-confirm

When you bind a folder, SkyeLab records the real folder the path pointed to at that moment. If the path later
points somewhere else, the binding turns **stale**: it shows a yellow warning and no agent starts under it. This
happens when:

- the path became a symlink, or a symlink was pointed at another folder (it now leads to a different folder),
- the binding was written by an older SkyeLab that didn't record the folder (bound without confirming),
- the path can't be resolved at all, for example a moved folder or a broken link (it can't be found).

The row says which, in one sentence, and shows where the path leads now. If the new folder is right, click
**Re-confirm**. If not, fix the folder on disk or remove the binding (the unlink button).

## GitHub per account

Each account's own GitHub login, and how Commit, Push, Pull and Open PR use it: see
[user-guide-github-accounts.md](user-guide-github-accounts.md).
