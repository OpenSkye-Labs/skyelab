# User guide: threads

[Back to the user guide](user-guide.md)

1. Click **Add** under Projects and pick a folder.
2. Select the project and click **New** under Threads.
3. Type a prompt and press <kbd>↩</kbd> (or click **Send**). <kbd>⇧↩</kbd> starts a new line, and <kbd>⌘↩</kbd>
   (<kbd>Ctrl+↩</kbd>) always sends. To make Enter add lines instead, change **Settings → Chat → Send shortcut**:
   **⌘ + Enter for multiline prompts** (Enter sends a one-line prompt; once it has a line break, only ⌘↩ sends) or
   **⌘ + Enter always**. While a `@`, `/` or `$` menu is open, Enter picks the highlighted item.
   Markdown is styled as you type, with list and code-block keys (**Settings → Chat → Rich text composer**).

**Scratch threads** are for quick questions outside any project. Run **New Scratch Thread** from the palette and pick
an account (none is highlighted, so Enter waits for your pick). SkyeLab makes that account's scratch folder (`scratch/<account>` in its data folder) on first use, binds
it to the account you picked and lists it as the project **Scratch · <account>**. No pick, no thread. Remove the project or its binding like any other.

### The composer

The prompt box, its menus, mentions, chips and cites: [the composer](user-guide-composer.md).

### Thread details

The thread details card (<kbd>⇧⌘B</kbd>, floating over the chat) holds the thread's folder, branch, git actions,
scripts, delegated agents, pull request and editor, and every account's usage. Details and the dialog backdrop:
[user-guide-thread-details.md](user-guide-thread-details.md).

### Permissions, questions and plans

The composer's permission chip (**Ask ⌄** on a new thread, the default) picks what the agent may do without
asking (switching to **Full access** from another mode confirms first; Settings → Chat → Default permissions sets
what new threads start in). Approvals and the agent's questions dock on top of the composer; plans show as cards in the thread. Each mode, and how answering works:
[user-guide-permissions.md](user-guide-permissions.md).

### What the timeline shows

Streaming text and thinking, tool calls and edits, subagent cards, visual replies (`html_render` charts, diagrams and
mockups), the files each turn changed, a banner when a turn fails, the left-edge timeline minimap (for jumping across
turns in threads with two or more messages), and find in thread (⌘F / Ctrl+F):
[user-guide-timeline.md](user-guide-timeline.md). To give inline visual replies more horizontal room, change **Card
width** in **Settings → Chat → Visual replies** (**Standard** 728 px, **Wide** 960 px, or **Full** up to 1280 px or the
available viewport width, capped at 240–1600 px); **Restore defaults** in Settings → Chat resets it to **Standard**.

### Finding and managing threads

Search, titles, drafts and prompt history, the thread and project menus, imported sessions, unread, keys and Open in editor: [user-guide-managing-threads.md](user-guide-managing-threads.md).

### Browser tabs

Browser tabs (yours and the ones agents open) are in [User guide: browser tabs](user-guide-browser.md).

### Delegated threads

An agent can hand work to another thread with SkyeLab's MCP tools (`start_thread`, `send_message`,
`wait_thread`, and others). The new thread appears in the sidebar marked unread; the page you're on stays. Its header's breadcrumb links back to the
parent, and the parent's thread details card lists it under **Subagents**. A child thread always runs under its
caller's own account, in any project where that account isn't turned off; a start into a project that turned it off
is refused and no thread is created. A delegated thread can
delegate once more (two levels), and a thread can have four children running at a time. That limit also holds
when a stopped child is sent a new message, by its parent, from another device or by you: it stays stopped and its
header says why. Once you stop a thread, it can't start or message other threads, even with a call
it had already sent. When `wait_thread` sees a child's turn end, it also returns that turn as data: whether it failed, its
result text, how long it took, what it cost and which files it edited, so the parent doesn't parse the child's reply.
Codex threads get the same tools, with the same account rule. On Windows they work the same way (not yet tested on a real Windows machine).
