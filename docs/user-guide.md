# User guide

Shortcuts are shown for macOS. On Linux and Windows, use <kbd>Ctrl</kbd> for <kbd>⌘</kbd>.

## Command palette

Press <kbd>⌘K</kbd> or <kbd>⇧⌘P</kbd> to find anything: an action (with its shortcut), a project to switch to, a
thread to open, or a terminal, Changes or browser tab to go to. With nothing typed it lists the everyday **Actions** (new thread, go
to file, search, add project, pull requests, issues, usage, settings, theme) and your **Recent threads** (the twelve
used last); type to find any other action. Typing searches everything, grouped under **Actions**, **Threads**,
**Projects**, **Scripts** and **Tabs**, best match first, with the matched letters in bold. Threads of every project are
also found by their messages: type a few words from a prompt or an answer and threads with one message holding every
word, in any order, list after the rest, with their project's name and the matched line. Put words in double quotes
(`"hungry lion"`) to find them only written together. Words under three letters
are matched in the same message as the longer ones; a query of only short words (`go to`) looks for them written
together. Type a few letters in order (`os` finds
**Open Settings**), move with the arrow keys (they wrap around) or the mouse, press <kbd>Enter</kbd> to run it and
<kbd>Esc</kbd> to close. Rows with a chevron open a page: **New thread in…** (pick a project), **Change theme**, and on
another machine **Forwarded ports**. <kbd>Esc</kbd>, <kbd>Backspace</kbd> in an empty search, or the Back row above the
search go back from a page. The action runs
where you were, so actions that only make sense in a thread or in Settings are listed only while you're there.
In a terminal on Linux and Windows, <kbd>Ctrl+K</kbd> stays the shell's; use <kbd>Ctrl+Shift+P</kbd> there.
While the window shows another machine, the palette lists that machine's projects and the selected project's
threads, and opens them there. A toggle such as **Toggle Sharing on Tailnet** or **Toggle Archived Threads** shows a ticked box while it is on.

## Keyboard

Moving between areas, finding text, and rebinding keys (`keybindings.toml`): [user-guide-keyboard.md](user-guide-keyboard.md).

## Files

The **Files** tab (a tree of the thread's folder), **Go to File** (<kbd>⌘P</kbd>), **Search in Files** (<kbd>⇧⌘F</kbd>) and the **Preview** tab (which can also edit and save a text file): see
[Files](user-guide-files.md).

## Layout

The sidebar lists the threads of all your projects in one list: **Pinned** first, then **Working** (agents running
now, even on a page you're not looking at), then the rest by when they last changed: **Today**, **Yesterday**, **Previous 7 days** and **Older**. A thread
waiting for your answer is your turn, not the agent's: it lists by time, its row saying what it waits for. Each row
shows the title, then a line with the project (left out while the list is narrowed to one project, or while every listed thread is in the same one; screen readers still hear it), the account the
project's folder is bound to (**No account** in the warning color if it has none), the pull request opened from the
thread (**#24**, its icon and color showing open, draft, merged or closed, plus its checks while open) and the branch that thread works on, by the part after its last `/` (`feature/alpha-one` shows **alpha-one**, the part that tells threads apart; hover the row for the whole name) (its worktree's branch, else the branch its folder had checked out at its last turn or its own branch switch; another thread switching the folder doesn't change it, and a thread from before SkyeLab recorded branches shows none until its next turn). The composer's footer shows the branch the folder has checked out now; when that isn't the thread's own, it turns amber and its tooltip says which branch the thread ran on.
Beside the title is the thread's state (**Working 1m 12s**, counting up while the turn runs,
**Approval** while the agent waits for a permission, **Input** for its question, **Plan ready** for a plan to approve, **Failed**, **Interrupted**, **Done** for a finished turn you
haven't seen) or how long ago its last activity was (updates live while active): your last message or the agent's last finished turn, as in T3 Code (a status change, a rename or a relaunch doesn't move it, and the list is ordered by it). In the thread itself the line above the composer says **Working for 1m 12s**. Until a newly launched agent
reports its session, the line names the step it is on instead: **Starting Claude… 2s** (or Codex, Cursor or Antigravity), **Resuming Claude
session… 2s** when it continues a stored session, and **Starting MCP servers (3)… 4s** while the agent still connects
MCP servers (both at once on a resume). While the agent runs one of the account's own hooks (Codex's `hooks.json`, Claude's settings hooks such
as SessionStart) it says **Running hook sessionStart (…)… 12s** instead, and after 30 seconds a hint says where the hook
comes from and that Interrupt stops the turn. Hold the pointer still on a row for a moment to see its card (a click
holds cards back until the pointer moves again): the project's name and folder, the worktree and branch, the pull request (click to open it), the account with its provider, the bound folder
that picks that account, and when the thread was created and last updated.

Above the list are the search field (it finds threads by title or message text the same way as the palette, and a
row found by a message shows the matched line under its title), saved views (the bookmark button), the project filter (the folder button) and
**New thread** (**+**). The project
filter narrows the list to the projects you tick (**All projects** clears it); it also holds **Manage projects** and
**Add project**. **New thread** starts in the one project the list is narrowed to, or in your only project; otherwise
it asks which project in the palette (**New thread in**), whose last row is **Add project…**. The page highlights the
project of the thread or draft on screen, so Enter starts it there; with no thread on screen nothing is highlighted, so
pick a project (↑/↓ or a click) before Enter does anything. With no project at all
it opens Add project. Neither ever opens the system folder picker.

**Add project** opens a palette page with path completion, recent folders, New project and Clone from URL: see
[user-guide-projects.md](user-guide-projects.md). **Saved views** keep the ticked projects and the search text under a name: **Save current
view…** asks for one (a name you already used replaces that view), picking a view brings both back, and **Delete
view** removes one. An empty menu says what a view keeps. The view the list shows now is checked. Views are kept in `settings.toml` (`[[sidebar_views]]`),
projects by folder, so a project you remove is skipped. The **Working** header shows how many threads work now; click it to fold them away.

**Settle and snooze** move a thread off the list until you need it again (a check and an alarm clock on the hovered
row): see [user-guide-managing-threads.md](user-guide-managing-threads.md#settle-and-snooze).

A slim rail on the far left of the window switches what the window shows: **Home** (your threads; it reopens the
sidebar and the last thread you had open), **Bots** (coming soon), **Pull requests**, **Issues** and **Scheduled
tasks** at the top, and **Usage** and **Settings** at the bottom. Scheduled tasks, Usage and Settings each open a separate dialog. Click outside the dialog to close it, or use ⌘K to switch dialogs. Usage shows a yellow dot when an account is at 75%
of a usage window and a red one at 90% or when it is limited; its tooltip says which. The sidebar's bottom row keeps **Refresh threads**, which reloads
the thread list.

The center shows one page at a time: a thread, a new thread, Settings, or nothing open yet. Clicking a thread in the
sidebar (or picking it in the palette) switches the page; there are no center tabs. The window follows the thread's
project: the status bar, terminals and Open in editor use its folder. A thread you switch away from keeps
running, and its row keeps its state. A thread opens at its latest message, or where you left it scrolled up, also
after a restart. An agent that has sat idle for 10 minutes is ended to free its memory (not
while it has a background command, a subagent or a question open); your next message resumes its session, as after
a restart. A thread that starts on its own (delegated, or from another device) doesn't take
the page: its row says **Done** until you open it (see **Unread** below). While the agent waits on threads it delegated, or on subagents in its turn, a line over the composer says
**Waiting on N subagents** with their names: **Details** opens or closes the thread details card (Subagents lists them),
and **Stop** stops them (a subagent stops with the turn that runs it). When a delegated thread waits on you (an
approval, a question or a plan), the line says so instead (**Subagent needs approval**, **2 subagents need input**),
the parent's sidebar row shows **Approval** too, and **Open** shows that thread to answer it there. A delegated
thread is named as soon as it starts, so its row, the line and Subagents show its title, not its prompt. In the
parent's conversation, SkyeLab's own delegation tools read as actions (**Started a thread**, **Waiting for a
thread**, **Listed projects**) with the thread they acted on as a link; expanding one shows the prompt it sent.
Tools open in the right panel beside the
thread: **Changes**, browsers and **Devices**. The right panel's last tab (**+**, after the others) is **Open a surface**: Browser
(<kbd>B</kbd>), Terminal (<kbd>T</kbd>), Files (<kbd>F</kbd>), Search (<kbd>/</kbd>), Diff (<kbd>D</kbd>), Pull request (<kbd>P</kbd>),
Linked items (<kbd>L</kbd>), Device (<kbd>M</kbd>) and Side chat (<kbd>S</kbd>). Press the letter while that tab has
focus (<kbd>Esc</kbd> hides the panel), or click the row; a greyed-out surface says why under its name. Terminal opens in the drawer.
On a narrow window the panel floats over the thread: **Close panel** (×) at its top right, <kbd>Esc</kbd> or a click
on the dimmed thread closes it. A `file:line` link opens the file with that line a third of the way down, highlighted
for a moment.
The expand button at the panel's top right (**Maximize Panel**, on every tab that can fill the window) fills the window with it; press it again or <kbd>Esc</kbd> to put it back. A tab you can close shows a close × on the shown tab and when you hover it. Every right-panel and terminal tab has **Maximize Panel** / **Restore Panel** in its **…** menu; a terminal's also holds Split right, Split down, New terminal, Close terminal and Hide terminal. **Reopen Closed View** (<kbd>⇧⌘T</kbd>) brings
back the tab you closed last in this window: a browser tab on its page, the file preview on its file, or a Changes
tab while its thread is open. Terminals, side chats and agents' browser tabs don't come back.

**Thread details** (<kbd>⇧⌘B</kbd>, <kbd>Ctrl+Shift+B</kbd> on Linux and Windows) opens a card at the top right of the
chat: this machine and the folder, the branch with its git actions and Changes, project scripts,
side chats, where this thread came from (Lineage) and the agents it delegated (Subagents), its own account's usage, the pull request and the editor. It
stays open while you work, beside the conversation; press the button again or <kbd>Esc</kbd> to close it. With too
little room it floats over the chat ([details](user-guide-thread-details.md)).

The composer's account chip is the only one, and it always shows the account's name: on a narrow window other items
give way first. Opening a tool panel leaves the chat at least 608 points (its composer keeps its full row): the panel narrows
first, down to 280, then the sidebar hides. Notices sit at the chat's top right, never over the tool panel or the
thread details card; one with a button (**Undo**, **Restart**) stays 10 seconds of the window being in front, others 5.

<kbd>⌘[</kbd> and <kbd>⌘]</kbd> go back and forward between pages (<kbd>Alt+←</kbd> and <kbd>Alt+→</kbd> on Linux
and Windows, outside text fields), and so do a mouse's back and forward buttons.

The page's top row shows where you are (project / thread) and its actions, and at its right end four buttons show
and hide the thread details card (on Bots, Pull requests and Issues, which show no thread, only the sidebar and terminal ones) (<kbd>⇧⌘B</kbd>), the sidebar (<kbd>⌘B</kbd>), the terminal drawer (<kbd>⌘J</kbd>) and the right panel (<kbd>⌥⌘R</kbd>). These buttons work wherever the focus is, a terminal included. The drawer and the status bar: [user-guide-terminal.md](user-guide-terminal.md).
Drag
a panel's edge to resize it. Drag the sidebar's edge almost to the window's left edge and it fades; let go there and
it hides (anywhere else the drag only resizes it, down to its minimum width). A hidden sidebar comes back with
<kbd>⌘B</kbd> at the width it had, or from the thin handle that shows when you point at the middle of the window's
left edge: click it, or drag it to the width you want.

SkyeLab remembers the window's size and position, the right panel's width and whether it was open, and the page it
showed, in `settings.toml`. The first launch opens the window over most of the screen; a saved position on a display that is
no longer connected is ignored.

Narrow windows, several windows, quitting, and background mode: [user-guide-windows.md](user-guide-windows.md).

## Settings and themes

<kbd>⌘,</kbd> (or **Settings** in the left rail, the status bar or the palette) opens Settings as a window-sized
dialog over the app; **Esc**, a click outside it or the **×** closes it, and it reopens on the section you left.
Each window has its own. Type in **Search** at the top of its list (or press <kbd>/</kbd>) to find a setting by name
(it starts empty each time).
Sections with preferences have **Restore defaults** in the header.

**Settings → Appearance** picks a theme (each has a light and a dark side): **SkyeLab** (the default), **Classic** (SkyeLab's
original zinc and true black), **Skye**, **Graphite**, **Dawn**, **Grove**, and ports of **Catppuccin**, **Rosé Pine**,
**Tokyo Night**, **Kanagawa**, **Everforest**, **Gruvbox**, **Nord** and **Flexoki**, the **Mode** (System, Light or Dark), an **Accent color**, **Density** (Compact tightens rows) and
the **Text size** and **Code text size**. Changes apply at once in every window and are saved under `[appearance]` in
`settings.toml`. The palette has the same choices under **Change theme**.

Motion is brief and mostly instant: the palette opens and closes at once, dialogs fade in, and a sidebar or panel
you hide slides shut. With **Reduce motion** on in macOS (System Settings → Accessibility → Display), SkyeLab
shows every change at once. It reads that setting when it starts.

**Usage** in the left rail compares every account: its 5-hour and weekly limits, and what its turns cost and used today,
in 7 and in 30 days, per account and per project, with a daily chart of the chosen range (Today charts the last 7 days). Each limit bar says how old its reading is.
Readings come from the agents during turns, and also, while Usage or the thread details card is open, from asking
each account's own agent CLI every 5 minutes (`claude` or `codex`, with that account's config folder only; Cursor
doesn't expose rate-limit polling; SkyeLab never reads a login token). An account with no limits to read (signed out, an API key) is asked once an hour. When
asking fails, the account says **Couldn't refresh limits** with the reason under its bars and keeps its last
readings; SkyeLab asks again later, waiting longer after each failure (up to an hour). **Limited** still comes only
from a turn the agent was refused in, or from Codex saying a limit was reached.

**Settings → General → Advanced → Developer mode** is for people working on SkyeLab itself: a **Debug** chip in the
status bar, an overlay with frame times and live counts, and a debug log of network calls and child processes (no
prompts or secrets). [debugging.md](debugging.md) explains it.

## Updates

Checking for, downloading and installing updates: [user-guide-updates.md](user-guide-updates.md).

## Accounts and bindings

First-run onboarding (or **Open Onboarding** in the palette), binding folders to accounts, and a GitHub
login per account: see [user-guide-accounts.md](user-guide-accounts.md).
From T3 Code: a [daily-setup checklist](user-guide-daily-setup.md), and [the import](user-guide-projects.md#import-from-t3-code).

SkyeLab's usage data is [opt-in](user-guide-privacy.md), and every process it starts gets `DO_NOT_TRACK=1`.

## Threads

Starting threads, scratch threads, the composer, permissions, queueing and steering:
[user-guide-using-threads.md](user-guide-using-threads.md). Browser tabs, yours and agents':
[user-guide-browser.md](user-guide-browser.md).

## Scheduled tasks

Saved prompts that start a thread on a schedule (intervals, daily, weekdays, cron), missed runs, and the account
rule for unattended runs: [user-guide-scheduled.md](user-guide-scheduled.md). Open them from the rail's clock or
**Open scheduled tasks** in ⌘K.

## Pull requests and issues

The Pull requests and Issues pages, merging and reviewing a PR, and commenting on, closing or reopening an issue:
[user-guide-github.md](user-guide-github.md).

## Worktrees

Click **Local checkout** under the composer and pick **New worktree** before you send the first prompt. The thread then works in its own
git worktree at `<project>/.skyelab/worktrees/<slug>` on a new branch `skyelab/<slug>`, started from the branch the
thread details card's branch row shows as **From <branch>** (the current branch unless you pick another). The `.skyelab` folder is
added to the repo's local `info/exclude`, so it never shows up in `git status`.
After the first send the footer says where the thread runs: **Local** (the project folder) or **Worktree**.
A narrow footer moves the machine, then the checkout menu, into the **…** at its start. A side chat's has no machine chip.

The thread details card then has:

- **Changes** opens a diff of everything the agent changed in the worktree, committed or not; **Commit** counts
  only the files not committed yet, and says **Nothing to commit** when there are none (**Loading…** until the first read lands). It follows the folder live:
  an edit made in your editor or a terminal, a commit or a branch switch shows up within a second, as do the
  composer's change count and branch (see [live updates](user-guide-git.md#live-updates)). **Refresh changes** reloads it
  by hand. New files count in the card's **Changes vs** line too.
  A file with more than 5,000 diff lines, or the files after the first 50,000 lines in all, show one
  "Diff too large" row with the line count instead: open those in a terminal or your editor.
- **Open terminal here** opens a terminal in the worktree, on the thread's account.
- **Discard worktree** removes the worktree. Stop the agent first (**Stop Agent** in the command palette). If it has uncommitted changes, SkyeLab lists the
  files you would lose and asks you to confirm. The branch is kept.

## Branches, scripts and turns

The branch picker, project scripts, and per-turn checkpoints with rewind: [user-guide-git.md](user-guide-git.md).

## Other machines

Sharing this machine, device approval, delegation: [user-guide-remote.md](user-guide-remote.md). Your machines, ports: [user-guide-machines.md](user-guide-machines.md).
Apps outside SkyeLab (Claude Code, Codex) driving threads: [user-guide-outside-apps.md](user-guide-outside-apps.md).

## Device hub

The Devices tab lists your simulators and emulators and lets agents use them: [user-guide-devices.md](user-guide-devices.md).
