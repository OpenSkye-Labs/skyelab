# User guide: GitHub per account

[Back to accounts](user-guide-accounts.md)

Give an account its own GitHub login: in Settings → **Source control** press **Set up** on its row. That gives the
account the GitHub folder `~/.config/gh-<id>` and opens the login below. To use another folder, edit the account in
Settings → **Providers**, pick the account, click **Edit**, set its **GitHub folder** (an absolute path such as `/Users/me/.config/gh-work`) and press **Save**, then
press **Log in** in Source control. That
opens a terminal running `gh auth login` with `GH_CONFIG_DIR` set to that dir. SkyeLab never sees the token. The
**Source control** section then shows which GitHub user is logged in, and its button reads **Log in again** (to
switch to another GitHub user).

A thread's agent and its Changes tab's **Commit**, **Push**, **Pull** and **Open PR** use the thread's own account's
GitHub login, never the folder default's. Pages with no thread (Pull requests, Issues, project terminals and scripts)
use the folder's default account. If the account has none, Push, Pull and Open PR refuse ("isn't signed in to
GitHub") instead of using your global `gh` login.
Push only works for https remotes without credentials in the URL, and checks every push URL of the remote; ssh remotes
are refused, because an ssh key isn't tied to an account. The background fetch and Pull follow the same rules for the
remote's fetch URLs, and also refuse while the repo's own `.git/config` sets an upload-pack, a proxy or its own
certificates (the message names the key to remove); set those in your global git config instead. A thread's pull request status is read with the same account's `gh` (`gh pr view`), and never
for an account with no GitHub login: Details shows **Sign in to GitHub** instead.

An agent's own `git push` (in its shell) also asks only the account's `gh` for https credentials, never your
keychain or a helper from `~/.gitconfig`. Agents don't get your ssh-agent, and git's ssh transport fails for them.
To let one account's agents push over ssh anyway, add `ssh_agent = true` to that `[[account]]` in `accounts.toml`.

On a clean working tree the commit box folds away: no message field and no Commit, only **Push** and **Pull
request…** on one row, or, when the thread's account isn't signed in to GitHub, only its **Sign in to GitHub**.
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
these), and if the thread's account may no longer run in the folder it refuses. The text only fills the
fields: nothing is committed or opened until you click. If you edit the field while it writes, your edit stays.
Turn the sparkles off in **Settings → Diffs & pull requests → Generate commit messages and PRs**.
