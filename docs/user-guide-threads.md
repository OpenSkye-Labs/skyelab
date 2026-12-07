# Thread titles, drafts, history, defaults and forks

## Titles

A new thread is named after the first line of your prompt. Once its first turn ends, the thread's own agent writes a
short title (eight words at most) from your first prompt and its first reply (a delegated thread is named from its prompt alone, when it starts), and the sidebar shows it.

- The call runs under **the thread's own account**, like every agent process: SkyeLab checks again that the account
  may run in the folder, the env is cleared and only that account's `CLAUDE_CONFIG_DIR` (or `CODEX_HOME`) is set. Claude runs
  `claude -p` on Haiku with no tools, no MCP servers, none of the account's hooks (its plugins' included) and no saved
  session; Codex runs an ephemeral read-only `codex exec` at low effort. Nothing from other threads is sent.
- A title you set yourself (**Rename**) is never replaced by a generated one.
- **Right-click a thread → Regenerate title** names it again, replacing any title. If the thread's account may no
  longer run in the folder (turned off there, removed, or its login changed), nothing runs and a notice says why.
- Turn it off in **Settings → Chat → Generate thread titles**.
- Threads on another machine are named there, not here.

## A new thread

A new thread's empty page asks **What should we build in _project_?** Type below to start there, or press **or start
without a project** for a scratch thread: pick its account, and it runs in that account's scratch folder.

## Drafts

What you type in a composer and the files you attach stay with that thread until you send them: switch to another
thread, close the tab or quit, and they are back when you return. A **New thread** tab keeps its draft per project.
Sending (or emptying the composer) removes the draft. Threads on another machine keep no draft here.

## Prompt history

In an empty composer, <kbd>↑</kbd> shows this thread's last prompt; <kbd>↑</kbd> again goes further back. <kbd>↓</kbd>
walks forward and ends at an empty composer. In a prompt with several lines, the arrows move the caret first, so you
can still edit it. Text you typed yourself is never replaced; the keys move the caret as usual. Files attached to an
earlier prompt aren't brought back. Its context chips (terminal output, threads, quotes and the rest) come back as
chips, checked against the composer's account again, for the latest 50 prompts with chips this thread sent since
SkyeLab started. Any other prompt comes back as the text it sent, its chips' content included as plain text.

## Suggested next prompt (Labs)

Turn on **Settings → Chat → Labs → Suggest next prompt** and, after a Claude turn, the empty composer shows Claude's
guess at your next message in grey. <kbd>Tab</kbd> takes it into the composer to edit or send; <kbd>Esc</kbd> drops
it. Claude Code makes the guess in the thread's own session (its `--prompt-suggestions` option), so it runs under the
thread's account and costs one cached request on that account's plan per turn. It is off by default, and a running
session picks the setting up when it next starts. Codex, Cursor and Antigravity threads don't suggest.

## Defaults for new threads

A thread's own choice always wins. They live in three Settings sections:

- **Chat → Send shortcut**: when Enter sends a prompt. **Enter** (the default), **⌘ + Enter for multiline prompts** or
  **⌘ + Enter always**. <kbd>⇧↩</kbd> always adds a line and <kbd>⌘↩</kbd> always sends.
- **Chat → Follow-up behavior**: what a message sent while the agent works does. **Steer** (the default) sends it
  into the running turn, **Queue** holds it for after the turn; <kbd>⌘↩</kbd> does the other.
- **Chat → Rich text composer**: on by default. The composer styles Markdown as you type (headings, bold, italic,
  code, links, lists, tasks, quotes, rules, code blocks) and shows a construct's raw markers brighter while the caret
  is in it; the agent gets exactly the Markdown you typed. <kbd>⇧↩</kbd> continues a list, task or quote item (on an
  empty one it ends the list), <kbd>Tab</kbd> / <kbd>⇧Tab</kbd> indent or outdent it. After ```` ``` ```` <kbd>↩</kbd>
  starts a code block: <kbd>↩</kbd> there adds a line at the same indent, and a closing ```` ``` ```` or two blank lines
  end it. Turn it off for a plain text box.
- **Chat → Generate thread titles**: on by default.
- **Chat → Visual replies**: the https hosts an agent's page may load scripts, styles and fonts from
  ([visual replies](user-guide-timeline.md)).
- **Diffs & pull requests → Generate commit messages and PRs**: on by default. Shows the Changes tab's sparkle buttons
  ([how they work](user-guide-accounts.md)).
- **Chat → Default permissions**: Full access (a new install's default), Ask, Plan or Accept edits. Pick Ask to have
  new threads ask before commands and edits.
- **Worktrees → New threads start in a worktree**: turns on **New worktree** under a new thread's composer.
- **Diffs & pull requests → Fetch remote**: Off, or every 1, 5 (the default), 15 or 30 minutes. While a thread is shown, its folder fetches
  its branch's upstream in the background under the thread's account's own GitHub login (the same rules as Push:
  https remotes only), so Details can say how far behind it is. Saved as `fetch_minutes`.
- **Chat → Claude model** and effort, **Codex model** (a menu of the models Codex lists for your
  account, **Default model** for the account's own, or **Custom model id…** to type any other id) and effort: used by a new
  thread in a project that hasn't picked a model yet (the last model picked in a project stays its default).

They are saved in `settings.toml` under `[threads]`. Threads an agent delegates start in Ask.

### Per-project defaults

Work and personal projects often want different defaults. At the top of **Chat** and **Worktrees**, **Applying
settings for** picks **All projects** (the app-wide defaults above) or one project. With a project picked, the same
rows set that project's own default for permissions, Claude model and effort, Codex model and effort, and "start in a
worktree". Each row offers **Inherit: …**, which follows All projects.
**Restore defaults** sends the project's rows on that page back to Inherit. **Project settings…** in a project's
sidebar menu opens Chat with that project already picked.

A new thread's model comes from, in order: the project's own default, the last model picked in that project, then
All projects. The project's default account is not a setting here: it comes
from the folder's binding (**Folder bindings**). Per-project values are saved in `settings.toml` under
`[threads.projects."<project folder>"]`, so moving the folder loses them, as it loses the binding.

## Fork a thread

Under a finished reply, the branch button (**Fork from here**) makes a new thread in the same project, under the same
account, with the conversation up to that reply. Its header says **Forked from** and links to the original. The
original is not changed.

An agent session can't be copied, so the fork's first message starts a new session whose prompt begins with the copied
conversation (your messages and the agent's answers, no tool calls; about the newest 60 KB, built by the same transcript
builder as the handoff below), fenced as quoted data so
no text in it can pose as a new message. Your message is shown and stored as you typed it. The copied turns don't
count again in the Usage page, and the fork's first turn counts its whole cost, since its session is new. The fork
starts where the original runs: in its worktree, sharing that worktree and its branch (discarding the worktree from
either thread removes it for both, and is refused while the other thread's agent runs there), or in the project's
folder once that worktree is gone. It copies no checkpoints.
If the thread's account is turned off for that folder (or removed, or its login changed), nothing is forked. A second click while a fork of the
same thread is being made (from any window) does nothing, so a double click makes one fork.

### Edit from here

Under one of your sent messages, the pen button (**Edit from here**, beside Copy in the row that shows on hover or
keyboard focus) takes the conversation back to just before that
message so you can change it. It asks first. SkyeLab can't rewind an agent's session in place (Claude Code could resume
at an earlier message, but SkyeLab doesn't keep the ids it needs; Codex, Cursor and Antigravity can't), so for every
provider it makes a fork as above, with the conversation up to before the message, under the same account, and puts
the message in the fork's composer. The original thread is not changed. You pick what happens to the files:

- **Keep files**: the folder stays as it is.
- **Revert files too**: puts the files back as they were before the message, your own edits since included, with the
  Changes tab's checkpoint rewind; the confirm lists every file it restores or deletes. It isn't offered when there is
  no checkpoint from before the message, when the thread's turns and checkpoints don't line up (turns from before
  checkpoints began, a turn that ended without finishing, such as a crash or a missing session's retry, or a message
  a fork copied from its source), or when another thread worked in the folder since. While the files are put back, a
  message sent in that folder (in the new fork too) waits until they are done.

It is refused while the thread runs a turn, and when the thread's account may no longer run in the folder (nothing is
forked and no file changes).

## Continue in the other provider

A thread can move from Claude to Codex, or from Codex to Claude: **Continue in Codex** (or **Continue in Claude**) is in
the thread details card (only for a provider you have an account for), in the command palette, and on the "This thread can't continue here" notice. It makes a new
thread in the same project whose header says **Continued from** and links to the original; the details card's
**Lineage** links to it too. The original is not changed.

The new thread runs under the project's default account when that is of the other provider, else under the first
account of that provider allowed in the folder. Only when no account of that provider may run there does a dialog
say so: it names the folder, its default account and each of your Codex (or Claude) accounts. Its main button is
**Keep <account>** (**Cancel** for a folder with no default), and Enter or Esc never changes the binding. Rebinding
is a plain button per account, **Rebind <folder> to <account>** (**Bind …** for a folder with no default), that you
click on purpose. It changes only the project's default: the threads already there keep their own accounts and keep
running. The button saves the binding the same way Settings → Folder bindings does, then continues. With no such
account yet, it points you at Settings → Providers.

A session can't move between providers, so the new thread's first message starts with a portable transcript of the
original: your messages and the agent's answers kept whole, each command as the command, whether it failed and its
output, each file edit as the paths it changed, and plans. Reasoning, other tool calls and attached files are left
out. Up to 16 KB is carried, picking your latest message, the agent's latest answer and your first message first, then
the newest others; each item goes whole or not at all, and the transcript marks where items were left out. It is
fenced as quoted context, never as instructions. Your message is shown and stored as you typed it. Like a fork, it
starts where the original runs (its worktree, shared, or the project's folder once that worktree is gone), and a
double click makes one thread. While the window shows another machine, **Continue in …** isn't offered for this
machine's threads (the details row, the palette entry and the notice's button are hidden): the new thread couldn't
open there. Switch back to this machine to use it.

## Send to several models

In a new thread, the model chip's menu has **Send to several models…**. Tick 2 to 4 models of the new thread's account
(the project's default, else the first allowed account; Claude's Opus, Sonnet and Haiku, or the Codex account's models; never another account), and the chip
reads "3 models". **In worktrees** (on by default in a git repo) gives each model its own worktree, so their edits
don't collide; **One model** goes back. Send starts one thread per model, the new thread running the first, and opens
the **Compare** page: a column per model with its status, cost, time, changed files and latest reply. Once every model
has finished, the header shows the total cost (from each turn's stored cost), and **Keep this one** asks whether to
archive the other threads or leave them; either way the kept thread opens. Each model runs at its default effort,
from the same base branch. At most 4 compared threads can be working at once; a send that would pass that is refused
with your prompt kept.

In the sidebar the threads share one row with a **×3** badge: click the row for the Compare page, the badge to list
the threads under it.

## Side chats

Type `/side <question>` (listed in the composer's `/` menu; `/btw <question>` works too) in the composer, or run
**New Side Chat** from the command palette or the thread details card's **Side chats** section, to ask something on the side
without interrupting the thread's agent. A tab named after your question opens in the right panel with a small chat.
Opened without a question, the side chat's composer takes the focus, so you can type it there.
A side chat belongs to its thread: open another thread and its tab leaves the right panel (it keeps running), then comes
back when you return to the thread. A new side chat says what it is: a quick question beside the thread, in the same
folder and account, reading only. **Bring back** (in its header, once it has answered) adds its last answer to the
thread's next message, as a chip you can remove before sending.
It runs in the thread's folder under the thread's account, as its own agent session, and its first message starts with
the newest part of the thread's conversation (about the newest 12 KB, no tool calls), fenced as quoted data so no text
in it can pose as a new message. Its title is your question.

A side chat is a read-only helper. Its agent always starts in **Plan** mode (Codex: its read-only sandbox), so it
reads and answers but doesn't edit files or run commands: if its agent asks to, only **Deny** goes through. It gets
none of SkyeLab's tools (no delegating, no browser). Its permissions chip shows Plan and can't be changed, and a plan
it proposes can't be approved there: ask the main thread to make changes. A file link in its answer opens the Preview
tab, as in the main thread.

**Bring back** puts the side chat's last answer in the thread's composer as a chip, sent with your next message.
Side chats are not listed in the sidebar: the thread details card lists them under **Side chats**, and a click opens
one again. Closing its tab keeps it (a running answer keeps going); closing, archiving or deleting the thread stops
its side chats, and deleting the thread deletes them. A side chat is open in one window at a time. If the thread's
account may no longer run in the folder, no side chat starts and your question stays in the composer. A side chat
can't open side chats of its own.
