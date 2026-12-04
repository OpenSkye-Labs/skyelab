# Changes, files and git on another machine (protocol 1.12)

Part of [remote.md](remote.md). A thread on another machine gets the same Changes tab, Files tab, branch label and
Commit / Push / Pull / Open PR as a local one. T3 does the same: `vcs.*` and file reads run on the machine that owns
the thread. Here, that machine answers with the code its own panels use.

## The call

`git { at, op }` is answered with `Reply::Git`. `at` is `{"thread": id}`, or `{"project": id}` for a read before a new
thread exists there.

| op | answer | scope there |
| --- | --- | --- |
| `changes {ignore_whitespace}` | changed files with status and their diff rows | Browse folders **and** Run threads |
| `file_diff {path}` | one file's rows | Browse folders and Run threads |
| `list_dir {path}` | a folder's entries (Files tab) | Browse folders and Run threads |
| `read_file {path}` | its text (2 MB cap), or binary / too large | Browse folders and Run threads |
| `branch` | branch, ahead/behind, changed-file count | Browse folders and Run threads |
| `commit {message, paths, tree}` | the note ("Committed 1a2b3c4d") | Run threads |
| `push`, `pull` | the note | Run threads |
| `create_pr {title, body}` | the PR's URL, recorded on the thread there | Run threads |

Reads need Run threads too (security-first): Browse folders alone lists folders, it never read a file's contents.
Every op has its scope in R5's exhaustive map (`daemon/src/scopes.rs`). Writes name a thread only. Values are
bounded before anything runs (`GitOp::bad`): paths up to 4 KB with no NUL, text up to 64 KB, at most 10,000 commit
paths, and `tree` must be an object id. The client never sends `git` or a worktree choice to a machine older than 1.12
(`Client::git` fails at once with "update SkyeLab on <machine>"). It drops a diff whose rows name an unlisted file, and
listing names that couldn't be asked for again.

## What the serving machine checks

- **The folder** comes from its own store: the thread's folder (its worktree when it has one), or the project's.
  R5's `Reach` (`folders.rs`) checks it: inside a root (home, a project, a bound folder) and not hidden or denied. The
  one exception is the thread's own SkyeLab worktree (its row's worktree path): `<project>/.skyelab/worktrees/<name>`
  of a reachable project, or one in the data dir, and only when it holds nothing denied.
- **The diff and Commit keep to that folder** (`backend_git.rs`). git names files from the repo's root, which can be
  above the folder (a monorepo, a repo at home). The daemon asks git for that root (`skyelab_git::repo_root`), so a fake
  `.git` folder an agent made never moves it, and drops every changed file outside the folder, or hidden
  or denied in it, from the reply (`WireChanges::retain_files`), and refuses a commit that names one. A remote commit
  always names its files (never "every change"), so it takes only files the client was shown; concluding a merge,
  which needs every change, is done on that machine.
- **Files** (`thread_files.rs`) are listed and read by the daemon with the Files view's code (`skyelab_core::files`:
  nothing outside the folder, links never followed out). R5's rule applies below the folder too: no hidden part (so
  never `.git`, `.env`), nothing denied, whatever a link points at. Hidden entries are left out of listings.
- **The diff, branch and every action** go to the app (`Agents::git`, `workspace/remote_git.rs`). It checks that the
  thread's row still names the checked folder, then runs `changes_model::load_scope` (the Changes tab's read, bounded
  to 6 MiB of diff text per reply) or `changes_publish::work`. Those are the same fns its own buttons call: the
  binding as saved now must still resolve the folder to the thread's recorded account (`push_account`). Push, Pull and
  PR use that account's GitHub login (its gh config dir from the binding), and hooks run with the env allowlist
  (`hook_env`). Commit takes only the ticked repo-relative paths, and only while the tree is still the one the client
  was shown. The client never sends an account, a token or a config dir.
- **Links and case.** Every listed entry, diff file and commit path is checked as named and where its links lead
  (followed even when dangling, `Reach::keeps`): outside the folder, hidden or denied, it is left out or refused. A
  commit path must be plain names only (no `..`, no root). Paths compare as the file system does: any case on macOS
  and Windows (`under`), so `library/…` is `~/Library/…`.
- **The footer's count** is the daemon's: git status of the folder, filtered by that same rule (a rename counts only
  when both its names pass, as in the diff), so it always agrees with the Changes tab.
- Known limits: the app reads untracked files for the diff before the daemon filters the reply, so an agent that swaps
  a folder for a link and back at the right moment could slip a file's text past the check; a reply's size caps are
  spent before filtering (large hidden files can push shown ones to "too large"); `under` lowercases without Unicode
  normalization; a hard link is a plain file to these checks.
- **Hooks run.** A remote Commit, Push or Pull runs the repo's own git hooks there (pre-commit, pre-push and the
  rest), exactly as that machine's own buttons do, with the hook env allowlist. Whoever may run threads from another
  device may run those hooks.
- A file is read from one handle opened without following a link and checked to be the file at the checked path,
  never by the path again, so a link swapped in after the checks reads nothing.
- At most two whole-repo diff reads (`changes`, `file_diff`) run per device at a time (`git_reads.rs`); one more is
  refused with `too_many_requests`, and a client's poll keeps what it shows. A read the client gave up on still runs to
  its end there.
- Errors leave the machine with every path cut out (`serve_dispatch::without_paths`); the debug log records them
  through `debug::Entry::failed`, which redacts them.

## The UI here

- **Changes** (`changes_remote.rs`): a remote thread's footer button and the Commit & push actions open a Changes tab
  fed by `git changes`. It is read again every 4 s while open (a poll waits while a read is still out), and follows
  Retry onto the new connection. A git write waits up to 3 minutes on both sides (`GIT_WRITE_TIMEOUT`). That decision is polling, simple and bounded: a read
  that finds the same diff draws nothing. Commit / Push / Pull / Open PR send `git` writes. The right dock's "Open a
  surface" offers Files and Diff too (not Search, which reads this disk). Turns, rewind, line comments (no comment
  buttons are drawn) and generated commit text are local-only for now.
- **Files** (`files/tree_remote.rs`, `files/preview_remote.rs`): the Files tab lists the remote thread's folder, one
  folder at a time as it opens. Nothing is watched: Refresh reads the open folders and the change marks again. The
  marks come from `git status` (1.14), named from the thread's folder (untracked files read as added).
  A file opens read-only: no Edit, no Save, no "Open in editor", no Reveal. Images aren't fetched. A timeline file link
  opens in the Preview tab when it is inside the thread's folder there.
- **Footer** (`thread_remote_git.rs`): that machine's branch and changed-file count, read on open, after each turn
  that ends while the view is open (not each old turn a long thread replays), every 15 s while connected, and at once
  after a reconnect (a local footer follows a folder watch instead). A remote new thread offers the checkout menu: "New
  worktree" sends `TurnOptions.worktree` (1.12), and that machine starts the thread in a worktree of its own, as its
  checkout menu would.
- A machine older than 1.12 keeps R4's behavior: no Changes, no Files ("not available"), no branch, no checkout menu.

## 1.14: the `@` menu, Files marks and branch switching

| op | answer | scope there |
| --- | --- | --- |
| `files` | the files git tracks or would add, named from the folder (50,000 at most) | Browse folders and Run threads |
| `status` | changed files and their status, named from the folder | Browse folders and Run threads |
| `branches` | local branches, the current one, those checked out elsewhere | Browse folders and Run threads |
| `switch {branch}` | the note | Run threads |
| `create_branch {branch}` | the note | Run threads |

The daemon answers `files`, `status` and `branches` itself: each path is checked by the Files rule (`Reach::keeps`:
nothing hidden, denied, outside the folder or behind a link out). `switch` and `create_branch` act on a thread only
(never a project's folder), with a branch name up to 255 bytes and no control character, and go to the app
(`remote_git.rs`), which runs the local picker's own calls but refuses while any thread in that real folder works,
in any project (a turn, background work, or its row says running), while the folder has changes the client can see
(tracked changes, or an untracked file with no hidden part: the local picker asks to stash or carry them; across
machines nothing is stashed or carried unasked), and on a worktree thread. A hidden untracked file stays where it is;
if git would overwrite one, the answer is fixed words, never git's file list. A new thread's `TurnOptions.worktree_base`
(1.14) names the base of its new worktree there: a plain branch name, only with `worktree`, resolved as a commit there. The client never
sends these to a machine older than 1.14 and keeps only plain paths and bounded branch names. In the app: the composer's
`@` menu lists that machine's models and `files` (`thread_remote_git.rs`); the Files tree marks from `status`; the
footer's branch chip on a sent thread there is the branch picker (T3's branch toolbar; the details card stays local),
reading `branches` and switching there (`branch_picker_remote.rs`; the owner hands the
picker its target, so the picker never reads its thread view mid-update). On a new thread there with New worktree, the
chip picks the base instead ("From <branch>", reading `branches` at the project). A remote Changes tab follows the
shown thread of the same machine and folder (`changes_open.rs`), as a local tab follows its folder's thread.

## Not yet

Asking to stash or carry uncommitted changes before a remote switch, image previews, turns and rewind, and push on
change instead of polling.
