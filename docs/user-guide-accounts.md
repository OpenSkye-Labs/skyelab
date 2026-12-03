# User guide: accounts

[Back to the user guide](user-guide.md)

## Accounts and bindings

SkyeLab runs every agent on the account its folder is bound to: a Claude Code account, an OpenAI Codex account, a
Cursor account, or an Antigravity account. A folder with no binding never runs an agent.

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
  isn't. **Add account…** opens Settings → Accounts.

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

1. Open Settings (<kbd>⌘,</kbd>) → **Accounts** and click the **Add account** card. Pick **Claude**, **Codex**,
   **Cursor** or **Antigravity**, give it a name (`Work`; the id is made from it unless you type one), choose its
   config folder (`/Users/you/.claude-work`, or **Choose…**; left empty it is `~/.claude-<id>`, `~/.codex-<id>`,
   `~/.cursor-<id>` or `~/.antigravity-<id>`), then click **Add account**. Two accounts never share a config folder:
   adding or editing one onto a folder another
   account already uses is refused, since it would be one login under two names. Each account shows as a card: its provider
   mark in the account's color, its name (click it, or the pencil, to edit in place) and its config folder, with a
   copy button.
2. Press **Log in** on its card. For Claude that opens a terminal tab running `claude auth login` with
   `CLAUDE_CONFIG_DIR` set to the account's folder (and its GitHub folder as `GH_CONFIG_DIR`, when it has one), so
   the login lands in that folder and nowhere else. SkyeLab creates the folder first, private to you, and never sees
   the token. Signing in from a shell works too: `CLAUDE_CONFIG_DIR=~/.claude-work claude auth login`.

Each account card says whether that account is signed in: **Signed in as you@example.com**, **Not signed in** (and
**Log in** turns blue), **claude not found** (or codex, cursor-agent) when the CLI isn't on the PATH SkyeLab searched
(hover it for that PATH), or **Couldn't check sign-in** when the CLI couldn't answer (hover it for why). On a signed-in card the button reads **Log in again**: it signs
the account in afresh, for example as another user. Opened from the Dock,
Finder or a desktop launcher, SkyeLab reads PATH and a few setup variables from your login shell at startup (as a
terminal would), so CLIs in `~/.local/bin`, Homebrew or npm folders are found. SkyeLab asks the
account's own CLI with only that account's folder (`claude auth status`, `codex login status`, `cursor-agent status`, or an Antigravity ACP `session/new` probe), never reads a token,
and asks again once a Log in terminal ends, or when Settings opens a minute or more later. A card with a GitHub folder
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
binding shows as folder → account. Everything under that folder now runs on that account. A deeper binding wins over a
shallower one, so you can bind `~/work` to your work account and `~/work/oss-fork` to your personal one. Use **Test a
folder** to check which account a path resolves to. When it answers **No account** for an existing folder, **Bind to…**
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
footer, or **No account** in the warning color; a thread that started on another account than the folder's binding
shows its own. The header and the status bar no longer show the account, and this chip never shrinks to a dot or a few
letters. The status bar shows the folder. The Changes panel's ✨ buttons name the
account in their tooltip. To manage accounts, open Settings → Accounts (<kbd>⌘,</kbd>). If you send a prompt in an unbound
folder, the thread asks you to bind it first and offers a **Bind this folder to an account** button.

An agent keeps the account it started with. If you rebind (or unbind) the folder while a thread's agent is still
running, your next message to it is not sent, and neither is approving its plan or a permission or answering its
question (declining still goes through): the agent is stopped, your text stays in the composer, and the thread shows
**This thread can't continue here** with the reason, as reopening it would. Each send checks `accounts.toml` as saved
at that moment, so an edit made outside SkyeLab counts too; if the file can't be read, the send waits with an error
and the agent keeps running. When the folder is now bound to the other
provider, the notice offers **Continue in Codex** (or **Continue in Claude**); otherwise **Start a new thread**.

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

Give an account its own GitHub login: in Settings → **Source control** press **Set up** on its row. That gives the
account the GitHub folder `~/.config/gh-<id>` and opens the login below. To use another folder, edit the account in
Settings → **Accounts** and set its **GitHub folder** (an absolute path such as `/Users/me/.config/gh-work`), then
press **Log in** in Source control. That
opens a terminal running `gh auth login` with `GH_CONFIG_DIR` set to that dir. SkyeLab never sees the token. The
**Source control** section then shows which GitHub user is logged in, and its button reads **Log in again** (to
switch to another GitHub user).

Agents, project terminals and the Changes tab's **Commit**, **Push**, **Pull** and **Open PR** use the folder's
account's GitHub login. If the account has none, Push, Pull and Open PR refuse instead of using your global `gh` login.
Push only works for https remotes without credentials in the URL, and checks every push URL of the remote; ssh remotes
are refused, because an ssh key isn't tied to an account. The background fetch and Pull follow the same rules for the
remote's fetch URLs, and also refuse while the repo's own `.git/config` sets an upload-pack, a proxy or its own
certificates (the message names the key to remove); set those in your global git config instead. A thread's pull request status is read with the same account's `gh` (`gh pr view`), and never
for an account with no GitHub login: Details shows **Sign in to GitHub** instead.

An agent's own `git push` (in its shell) also asks only the account's `gh` for https credentials, never your
keychain or a helper from `~/.gitconfig`. Agents don't get your ssh-agent, and git's ssh transport fails for them.
To let one account's agents push over ssh anyway, add `ssh_agent = true` to that `[[account]]` in `accounts.toml`.

On a clean working tree the commit box folds away: no message field and no Commit, only **Push** and **Pull
request…** on one row, or, when the folder's account isn't signed in to GitHub, only its **Sign in to GitHub**.
**Pull request…** stays hidden while the account is signed out; the sign-in note says why.

**Commit** commits the ticked files. The Changes tab starts with the files this thread changed ticked (since its
first turn; a thread that hasn't run a turn ticks the tracked changes), never an untracked file the thread didn't
make. Change a tick and the tab keeps your choice until the next commit. Each thread keeps its own ticks: show
another thread in the same folder (a child, a new thread) and come back, and your ticks are as you left them. The
ticks are exactly what Commit takes (**Commit 3 files**): an untracked file, such as a `.env` that isn't ignored, goes
in only when you tick it. An untracked file that was there before the thread started stays unticked even if it
changes later. With none ticked, the button reads **Tick files to commit** and commits nothing (and the sparkle asks
you to tick files first, so a file's content never goes to the agent unticked). During a merge, cherry-pick or
revert, tick every file: git concludes those only with every file, so Commit refuses otherwise (move or ignore
untracked files you don't want, or commit in a terminal). If anything changed since the tab loaded, Commit refuses; refresh, look again, and
commit. Repo hooks run on Commit, Push and Pull, with the same clean environment; if a commit hook adds files you
didn't review, the commit is undone and they stay staged. When the repo is shared with another account (one of its
worktrees, a folder inside it, a folder around it, its hooks folder, or the repo itself is bound to another account or
to none), the hooks are skipped and
the note says "Hooks skipped: this repo is shared with another account": another account's agent could have written
them (or "couldn't confirm this repo is single-account" when SkyeLab couldn't list the repo's folders). A worktree
counts wherever it is, even one missing from git's own list. Filters, merge drivers and signing programs set only in
the repo's own `.git/config` don't run either (put them in your global git config to use them). Push never pushes
submodules.

**Generated commit messages and PRs.** The sparkle next to the commit message asks the thread's own account's agent
for a conventional commit message (a subject of 72 characters at most, and a short body when it helps) from the
diff Commit would commit: the ticked files, or the tracked changes with none ticked. With none ticked, Commit
commits the tracked changes in the project's folder; when the project is a subfolder of a bigger repo, the rest of
that repo is left alone. The sparkle next to the PR title
writes the title and description from the branch's commits and its diff against its base (`origin/HEAD`, else
`main` or `master`), filling the repo's PR template (`.github/pull_request_template.md` and the usual other
places) when it has one. Both send only files inside the thread's folder, never ignored files, and at most 60 KB of
diff (the rest is cut, with a note). The thread's title and last prompt go along as context. The agent gets no
tools and keeps no session, and none of the account's hooks run (so a hook of yours that checks prompts doesn't see
these), and if the folder is now bound to another account it refuses. The text only fills the
fields: nothing is committed or opened until you click. If you edit the field while it writes, your edit stays.
Turn the sparkles off in **Settings → Diffs & pull requests → Generate commit messages and PRs**.
