# Thread details

The thread details card sits at the top right, for the thread on screen. The first button at the
page's top right opens and closes it (<kbd>⇧⌘B</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>B</kbd> elsewhere), and so
does <kbd>Esc</kbd>. It stays open while you work beside the conversation: the chat moves left and narrows to make
room for it, down to 640 px, and moves back when the card closes. When the window, the sidebar or the right panel
leave the chat less than that, the card floats over the chat instead, and a click outside it closes it. Everything in it acts on the thread's own folder under its
bound account.

- **Environment:** this machine's name, with a button that opens the thread's folder in Finder (or your file
  manager). On a git repo, then:
  - **The branch** opens the branch picker (a worktree thread shows its own branch, which doesn't switch). When the
    branch tracks an upstream, the row ends with how far apart they are (**2 behind / 1 ahead**), counted after the
    background fetch (Settings → Diffs & pull requests → **Fetch remote**). If that fetch failed, a line under the row says why.
  - **Pull N commits** shows while the upstream is ahead. It runs **Pull** (below).
  - **Commit & push** opens a menu that says which GitHub login pushes (the thread's account's own `gh` login, read
    against `accounts.toml` as saved now; if the folder has been bound to another account since, it shows the refusal
    Push would give instead), then
    **Commit**, **Commit & push**, **Push**, **Pull** and **Open PR** (**View PR** once the thread has one). Pull fetches,
    then fast-forwards the branch to its upstream; it refuses when the folder has uncommitted changes to tracked files,
    when the branch has no upstream yet, and when the branch has commits the upstream doesn't (merge or rebase by hand). Each runs in the
    Changes tab with the same checks as its buttons there: the folder must still be bound to the thread's account,
    and Push and Open PR need that account's GitHub login. Without one, the menu says **This folder's account isn't
    signed in to GitHub.**, **Commit & push**, **Push**, **Pull** and **Open PR** are dimmed and say why, and
    **Sign in to GitHub** opens Settings → Source control on that account's own **Set up** or **Log in** button (never
    another account's). The Changes tab says the same, with its own **Sign in to GitHub** button, and keeps **Push** and
    **Pull request…** off until then. Commit and Open PR use the message and title typed in
    Changes (its **Pull request…** button shows the title field); with none typed, the field is focused and nothing runs.
  - **Changes vs <base>** shows the lines added and removed since the worktree's base commit, or since `HEAD`
    (untracked files aren't counted), and opens Changes.
  - A worktree thread also has **Open terminal here** and **Discard worktree** (see **Worktrees**).
- **Actions:** **Add project script** (or **Run project script** once the project has some) opens the project's
  scripts: run or remove one, or add one with a name and a command (**Add**, or <kbd>Enter</kbd> in the command
  field). **Continue in Codex** (or **Continue in Claude**) starts a thread under the other provider with this one's
  history (see [Threads](user-guide-threads.md#continue-in-the-other-provider)).
- **Lineage:** the thread this one was forked or continued from (**Forked from** / **Continued from**).
- **Subagents · N running:** the threads this thread's agent delegated, by title (hover for the whole title). One
  working now shows how long it has run (**12s**, **3m**, **1.5h**), after what it waits on you for if anything
  (**Approval · 12s**, **Input**, **Plan ready**). The rest show how they ended: **Done** with how long they ran and what
  they cost (**Done · 3m · $0.62**, also after a relaunch), **Failed**, **Interrupted**, or **Stopped** for one cut
  short or that never got going. Click one to open it.
- **MCP servers:** one row with how many servers are connected (**MCP servers · 14 connected, 12 not**, or
  **· agent stopped** once the agent ended). Only a server that needs you (**Needs sign-in**, with its **Sign in**
  button, or **Failed**) gets a row of its own under it. Click the row for the full list: the servers the thread's
  latest agent process was given and what it reported for each:
  **Connected**, **Starting**, **Failed** (hover for the error when the agent gave one), **Needs sign-in**,
  **Not connected** or **Cancelled**. A Claude thread lists its account's claude.ai connectors too (named like
  `claude.ai Slack`); one you never connected on claude.ai reads **Not connected**, in muted text, with no Sign in
  button: connect it in your claude.ai connector settings, then restart the agent session. It shows once an agent has started; a new process (a resume, **Restart Agent Session**) starts the
  list over. See [Accounts](user-guide-accounts.md) for which servers load.
  A server that **Needs sign-in** has a **Sign in** button. It opens a terminal tab, **Sign in: <server>**, that runs
  the agent's own login for that one server (`claude mcp login <server>`, or `codex mcp login <server>` on a Codex
  account) in the thread's folder, under the account that folder is bound to. SkyeLab refuses when the folder is no
  longer bound to the thread's account. When the login finishes, a notice offers **Restart**: the running agent loaded
  its servers when it started, so the new sign-in reaches it only in a new process (your next message resumes the
  session there). Codex reports a missing sign-in as a failed start whose error says to run `codex mcp login`;
  SkyeLab shows those as **Needs sign-in** too.
- **Context:** how full the thread's context window is after the agent's newest model call: a bar, the percentage
  and the tokens against the window (**170k / 200k**). The window is the one the agent reports (Claude Code at the end
  of each turn, Codex with every reading), else the model's known window (200k for Claude, 1M for a `[1m]` model);
  with neither, only the tokens show. From 80% the row turns amber (red from 90%) and says to send `/compact`, which
  makes the agent summarize the conversation and free the window. The row appears once the agent has reported a
  reading. The composer footer shows the same reading as **42% context** on its right, with **· /compact** from 80%.
- **Usage:** only the thread's own account, with **This thread** under it (other accounts' usage is on the Usage page,
  never in a thread's card): its whole name
  (a long one wraps, never cut) and its provider unless the name already says it, and a small bar per window it reported
  (**5h**, **Weekly**) with the percentage used and how old that window's own reading is (**3m**). A window whose reset
  time has passed is dimmed and reads **reset**: its old percentage no longer holds. When the newest reading says the
  account is refused, the line reads **Limited · resets in 2h 14m** in the warning color until the reset; a refusal
  that names no reset time reads **Limited** for 6 hours after its reading, then stops showing. The readings come from
  what the agents already report in that account's threads (Claude's `rate_limit_event` lines, Codex's rate-limit
  updates); SkyeLab never asks an account for them. An account with nothing reported yet shows **—**.
- **Pull request:** the pull request opened from the thread. Without one, **Link pull request…** takes a pasted
  `https://github.com/<owner>/<repo>/pull/<number>` link (anything else is refused) and keeps it on the thread; it
  then shows here and as the `#<number>` badge on the thread's sidebar row. The unlink button at the end of the row
  forgets the link (the pull request itself is untouched) without asking; the notice that follows has **Undo**.
  While the PR is open, the merge icon before it opens **Pull request actions** (merge, approve, request changes,
  comment; see the user guide's Pull requests section), and the row is read again after an action.
  Once read, the row shows the PR's state (**Open**, **Draft**, **Merged**, **Closed**, colored like its sidebar badge),
  then its checks (passing, running, or **N checks failing** with each failing check listed; click one to open its
  page) and its review (**Approved**, **Changes requested**, **Awaiting review**). SkyeLab reads it with the thread's
  account's own `gh`, only while the thread's folder is still bound to that account, one PR at a time: an open PR
  every 5 minutes, and the shown thread's again on window focus or when you open it if its last read is a minute old. A merged PR is never read again, across restarts too. A closed one is read again only when you open its thread or focus its window, at most once an hour, so a reopened PR turns Open
  (linking another PR starts over). An account with no GitHub login shows **Sign in to GitHub** (it opens
  Settings → Source control) and `gh` is never run for it. The sidebar badge takes the state's icon and color, with a small
  check mark, dot or cross for the checks while the PR is open.
- **Editor:** **Open in <editor>** runs the editor described under **Open in editor**. The arrow lists the editors on
  your PATH (VS Code, Cursor, Zed, Windsurf, Sublime Text); picking one opens the folder in it and saves it as
  `editor` in `settings.toml`.

With no thread on screen, the card shows no account's usage; it points you at the Usage page, which shows every account.

## Dialog backdrop

Dialogs (the palette, Add project, Rename) dim the window behind them. GPUI can't blur the window's own content, so
the backdrop is the window's background color at 75%.

## Usage page

**Settings → Usage** (also **Usage** in the sidebar footer, or **Open Usage** in the palette) puts every account in
accounts.toml side by side. Pick **Today**, **7 days** or **30 days**, and **Cost** or **Tokens**:

- the total, then one line per account with its turns, its share of the total, its newest 5h and weekly readings and
  **Limited · resets in …** while it is limited;
- **Daily cost** (or tokens) for the last 30 days, one stacked bar per day in each account's color;
- **Projects**: each project's cost, tokens and turns per account, highest first.

The numbers are what this machine's agents reported at the end of each turn (Claude reports a cost, Codex only
tokens); SkyeLab never asks an account. Imported session history isn't counted, and a deleted thread's turns still
are. Claude reports a running total for its process (and, since Claude Code 2.1.277, for a resumed session), so
each turn counts what it added to that total; turns stored by older SkyeLab builds were corrected when the store
upgraded. Claude's cost is its own estimate from list prices, not a bill.
