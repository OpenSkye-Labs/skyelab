# Adding projects

Part of the [user guide](user-guide.md).

**Add project** (the palette, the project filter, or New thread with no project) opens a palette page, as in T3:

- **Type a path** (`~/code/app`, `/srv/x`): the folder's subfolders list as you type, each with its git branch when it
  is a repo. ↑/↓ move, **Tab** completes the highlighted folder into the field, **Enter** on a folder opens it, and
  **Enter** on the top row (**Add ~/code/app**) adds the folder you typed.
- With nothing typed, **Recent** lists earlier projects, bound folders, then folders your accounts' agents worked in, that aren't projects yet.
- **New project** takes a name (it goes next to your current project, else in `~/code`, else home) or a full path,
  then creates the folder and runs `git init`. A folder that already has files is refused.
- **Clone from URL** takes a plain `https://` URL (no ssh, no login in the URL). The clone runs with the chosen
  account's own GitHub login, or with no login at all (public repos only), never your default `gh` or keychain. A
  failed clone leaves nothing behind and binds nothing.
- **Browse…** is the system folder picker, for when you'd rather click.

Every way in ends on the same question, **Which account does <folder> run on?**: your accounts, **Add account…**
(Settings → Providers) and **Leave unbound** (agents then ask before they start). No row is highlighted when it opens, so
Enter binds nothing until you pick one. A folder that already runs on an
account (through its own or a parent's binding) is added on that account without asking.

## Import from T3 Code

**Import from T3 Code** brings T3 Code's projects and threads into SkyeLab. Open it from **Settings → Projects →
Import from T3 Code → Review…**, from the **T3 Code** card on onboarding's **Import** step (shown when T3 Code's data is
on this machine), or with **Import from T3 Code…** in the palette.

- **What it reads.** T3 Code's own data folder: `$T3CODE_HOME`, else `~/.t3`, on every OS. SkyeLab only reads it and
  never changes it. While T3 Code runs, its database is read in place, read-only; when T3 Code is closed, SkyeLab
  reads a private copy in its own data folder and deletes the copy when the read ends. The import refuses, and says so,
  while T3 Code is migrating its data or busy writing, and when T3 Code's data has a shape it doesn't know.
- **The preview.** Each T3 project is a row: its name, its folder (wrapped, never cut off), how many threads it has,
  how many of them will be read-only, how many are archived, and the scripts it brings (with their commands; a script
  that runs in each new worktree says so). No row starts ticked: tick each folder you want, or pick an account for it,
  which ticks it. A folder that no longer exists can't be ticked.
- **Accounts.** Each row shows the account its folder will be bound to; ticking a row accepts it. It is suggested
  from the account whose config folder (`CLAUDE_CONFIG_DIR` or `CODEX_HOME`) and provider ran most of that project's
  threads in T3, and the row says how many ("Suggested: 143 of 145 threads ran under it"). When no account matches,
  or two tie, the row says **No suggestion; pick an account**, the picker says **Choose account** and **Import** stays off until you pick one or untick
  the row. Nothing falls back to a default account. A folder already bound keeps its binding (shown with a lock).
  No account is ever suggested for a temp folder (the system temp folder, `/tmp`, `/var/folders`, `/dev/shm`, `$XDG_RUNTIME_DIR`
  and anything in them), `/opt` or `/srv` or anything in them, your home folder or one above it, another user's home,
  a disk, volume or mount root, or a folder that holds another listed project or a folder already bound in SkyeLab,
  since binding it would run every unbound folder under it on one account. An instance whose config folder T3 sets through its environment matches no account.
  Nothing is bound until you press **Import**; a folder whose binding changed on disk since the preview is left out,
  and the result says why.
- **What comes over.** Projects (name, folder, scripts), and each thread's title, start and last-update times,
  archived state, and your messages and the agent's text replies. Tool calls, diffs, costs and attachments don't: a
  message that had attachments says how many were left out.
- **Continue or read-only.** A thread can be continued in SkyeLab only if it ran under the same account its folder is
  bound to and its session file is in that account's folder; sending then resumes the same Claude session or Codex
  thread. Every other thread is **read-only history**: it says where it ran (and, on its own account, why it can't
  continue: no session left, a worktree outside the binding, a folder that's gone), and it can never be sent
  to, resumed, forked, handed off or side-chatted, from this window, another device or the command line. Threads from
  T3 Code's older (v1) storage are always read-only.
- **Big imports** run in the background with a progress bar; **Stop** ends it after the current batch, and what was
  imported stays.
- **Importing again** adds only threads that are new. Known limits: new messages in a thread you already imported
  don't come over, and a T3 project whose folder moved comes in as a second project.
- A script whose command is over 256 KiB is left out rather than cut, and the import refuses T3 Code's
  `settings.json` when it can't be read whole.

