# User guide: threads

[Back to the user guide](user-guide.md)

1. Click **Add** under Projects and pick a folder.
2. Select the project and click **New** under Threads.
3. Type a prompt and press <kbd>↩</kbd> (or click **Send**). <kbd>⇧↩</kbd> starts a new line, and <kbd>⌘↩</kbd>
   (<kbd>Ctrl+↩</kbd>) always sends. To make Enter add lines instead, change **Settings → Chat → Send shortcut**:
   **⌘ + Enter for multiline prompts** (Enter sends a one-line prompt; once it has a line break, only ⌘↩ sends) or
   **⌘ + Enter always**. While a `@`, `/` or `$` menu is open, Enter picks the highlighted item.

**Scratch threads** are for quick questions outside any project. Run **New Scratch Thread** from the palette and pick
an account (none is highlighted, so Enter waits for your pick). SkyeLab makes that account's scratch folder (`scratch/<account>` in its data folder) on first use, binds
it to the account you picked and lists it as the project **Scratch · <account>**. No pick, no thread. Remove the project or its binding like any other.

### The composer

- **Attach** (the paperclip), drag files onto the composer, or paste an image or copied files. Images (PNG, JPEG,
  GIF, WebP), PDFs and text files work: up to 100 files and 80 MB per message, images up to 10 MB each and other
  files up to 5 MB. Images sit in a row of thumbnails above the prompt, each with an × to remove it; a click opens
  one large, so you can check it before sending. Other files go into the prompt at the caret as chips (see **Context
  chips** below); deleting a file's last chip removes the file. Claude gets them as image and
  document blocks. A PNG or JPEG over 5 MB is scaled down to fit Claude's 5 MB image limit for every account, so
  the image still works if you switch the thread to Claude; a GIF or WebP over 5 MB is refused on a Claude account.
  Codex gets images and text files, not PDFs. A thread on another machine takes up to 10 files and 4 MB in all per message.
- **Context chips.** Terminal output (**Add to prompt**), a thread or pull request from **`#`**, diff comments, an
  issue, a side chat's answer and a **Quote** go into the prompt at the caret as chips, like files. The caret steps
  over a chip, <kbd>Backspace</kbd> deletes it whole and undo brings it back; copy and paste in the composer and the
  prompt stash keep chips. Click a chip to open its source: a thread or pull request chip opens its thread, a diff
  comment chip the Changes tab, and any other shows its text above the prompt (click again to hide it). The agent
  reads each chip's name where it sits, and gets its text after your message (a quote before it). A saved draft
  (a new thread's page you leave, or one after you quit) keeps context chips as their names, in plain text.
- **Drop a folder** on the composer to add its path to the prompt (`@src/assets`, or its full path when it is outside
  the project). Nothing in it is read or sent; the agent reads the folder itself. Only on threads on this machine.
- **Long pastes become files.** Pasting 32 KB of text or more attaches it as `pasted-text.txt`
  (`pasted-text-2.txt`, … after that) instead of filling the prompt. **Paste as text** under the composer puts the
  last one back into the prompt, and <kbd>⌘⇧V</kbd> (<kbd>Ctrl+Shift+V</kbd>) pastes what's on the clipboard now
  straight into the prompt, however long. A prompt over 120,000 characters isn't sent: the composer says by how much and keeps
  your text.
- **Your sent message keeps its chips**: under its text, a chip for each context and file it carried, and its images
  as thumbnails, also after you quit and reopen SkyeLab. Click a chip to see its text (a file's, or the context the
  agent got) under the chips, with a Copy button for the whole text (a long one shows its start); a thread or pull
  request chip opens its thread. A queued message keeps its own chips, and a fork keeps those of the messages it copies. The context's text isn't repeated in
  the message itself. Images and text files are kept with the thread in SkyeLab's own data folder (readable by your
  user only) and deleted with it. SkyeLab keeps up to 256 MB of sent files over all threads; past that the oldest go,
  and their chips say no preview was kept. On another machine's thread a message shows its chips too, but no
  previews or thumbnails (its files stay on that machine; both need this version). Messages from older versions still
  show an "Attached:" line. Click one to view it large: **+** and **−** zoom, **Fit** fits it to the window again, and
  <kbd>Esc</kbd> or a click outside closes it. An image over 16,384 pixels a side, or one that would take more than
  256 MB to show (a long animation or a 16-bit image counts what it really decodes to), reads **Too large to
  preview** instead, and one SkyeLab can't read says **Can't be previewed**; images in replies, the Preview tab and
  device screenshots do the same. SVG images in replies aren't drawn.
- **`@`** lists the folder's files: the ones git tracks and new ones it would add (ignored files don't show). Type to narrow it,
  then <kbd>↩</kbd> or <kbd>Tab</kbd> inserts `@path`; <kbd>Esc</kbd> closes it. Two or more letters that start a
  model's name (`@son`, `@gpt-cod`) also list up to eight of the thread's provider's models above the files: picking
  one inserts a reference such as `model:claude/sonnet` into the prompt, for the agent to read (to name a model for
  a thread it delegates, say). It doesn't change the thread's own model; the model chip does that.
- **`/`** at the start lists commands: SkyeLab's own (`/side`, below; `/model` opens the model picker; `/plan` and
  `/default` switch the thread to Plan or Ask; `/clear` starts a new agent session in the same thread, under its
  own account, with earlier messages kept above a **New session** divider; these run in the composer and send
  nothing), the CLI's own (`/compact`, `/context`, `/cost`, `/goal <condition>` to keep Claude working across turns
  until it holds, `/init`, `/review`, …), your
  account's `commands/` folder (in its config dir) and the project's `.claude/commands/`. SkyeLab starts Claude
  with only your user settings, so a project command may not run. Codex has no slash commands.
- **`$`** lists your account's skills (`skills/<name>/SKILL.md` in its config dir). Picking one inserts `/name` for
  Claude and `$name` for Codex. Commands and skills come only from the thread's own account.
- **Mentions show as chips** in the prompt once a space follows them, picked or typed: `@path` as the file's name
  in the accent color, `model:…` as the model's name with its provider's logo, `$name` and a leading `/name` with
  their own icon. A chip acts as one character: the arrow keys step over it, <kbd>⌫</kbd> or <kbd>⌦</kbd> removes it
  whole, and copying it copies its text. What is sent, saved as a draft, stashed or queued is the same plain text.
- **`#`** (titled **Threads and their pull requests**) lists this project's other threads and the pull requests
  linked to them. Picking a thread adds a chip with
  its title and last reply (up to 2,000 characters); picking a pull request adds a chip with its link and the title
  of the thread it belongs to. Each chip is sent after your message as a code block, like a terminal excerpt; click
  it to read the text, × to drop it. Hover a thread or pull request chip for the same card its sidebar row shows. Only threads that ran on this composer's account, in a folder where that
  account may still run, are listed, so another account's work never ends up in this account's prompt.
- **Quote** a reply: select text in one of the agent's replies (drag over it, or double-click a word) and a small
  **Quote** button shows where you let go. It adds the selection as a quote chip; the message sends it as a Markdown
  quote (`> …`) before what you typed, so you can ask about exactly that part. Scrolling hides the button.
- **Stash** a prompt for later: <kbd>⌘S</kbd> (<kbd>Ctrl+S</kbd> off macOS) sets aside what the composer holds (text,
  files and chips) and empties it. A **Stash** tab with the count sits on the composer's top-right edge; click it (or
  press <kbd>⌘S</kbd> in an empty composer) to list the stashed prompts, newest first. With only one stashed,
  <kbd>⌘S</kbd> in an empty composer restores it straight away. Click one, or pick it with
  <kbd>↑</kbd>/<kbd>↓</kbd> and <kbd>Enter</kbd>, to take it out of the stash and add it after what you have typed;
  × deletes one. There is one stash for all projects and threads; it keeps the last 20 and survives restarts.
  A restore brings everything back (text, files, quote, terminal and diff-comment chips), whatever account it was
  stashed under, so a quote of one account's agent can reach another account's agent this way. Only a thread,
  pull request, issue or side-chat chip is checked again: it comes back only on the account it was picked under,
  while that account may still run in its folder, else a note says it was left out. A
  restore that would pass 8 chips or 100 files is refused and the entry stays in the stash.
- **Dictate** (macOS): click the microphone left of Send, or press <kbd>⌘⇧D</kbd>. Words appear in the prompt at the
  cursor as you speak (replacing what you had selected), and the prompt is read-only meanwhile. <kbd>⌘⇧D</kbd> again
  or the check mark finishes; <kbd>Esc</kbd> or × puts your draft back as it was; Send finishes and sends what is in the
  prompt. Switching to another tab, or anything else that takes the focus out of the thread, ends dictation and keeps
  the words heard so far (switching to another app doesn't). macOS's Speech framework does the recognition on your Mac whenever it supports your language there, so
  the audio never leaves it. When it doesn't, SkyeLab asks first, with the microphone still off: **Dictation in
  en-US sends audio to Apple**. **Allow for en-US** remembers that language and starts; **Cancel** starts nothing and
  saves nothing. It asks again for each other such language; Restore defaults in Settings → Chat forgets the answers.
  While such a language is dictated, the pill says **Sent to Apple**. The first time, macOS asks for the microphone and for speech recognition;
  if you said no, the composer tells you where to allow it (System Settings → Privacy & Security → Microphone, or
  Speech Recognition). It uses your Mac's language. Linux and Windows have no dictation, so the button isn't there.
- **The model chip** (right of the composer: **Opus 5.5 High**) always names the model that will run. Until you pick
  one it shows the account's own default, with the tooltip **Account default model**: the model the thread's last run
  on the default reported, else the `model` in the account's Claude `settings.json` or Codex `config.toml` (SkyeLab reads only that
  field and never writes there), else Codex's listed default, else **Claude default**. It sets the model and effort for this
  thread: Opus, Sonnet, Haiku or Fable with effort Low to Max for Claude, or the models Codex lists for your account.
  The chip shows the provider's logo, and opens a picker: on the left, the folder's account (it's there to tell you
  which account runs; the picker never switches account or provider), in the middle a search box and the account's
  models with a check on the current one, and on the right the effort levels for that model. Type to narrow the list,
  <kbd>↑</kbd> <kbd>↓</kbd> and <kbd>↩</kbd> to pick, <kbd>⌘1</kbd>–<kbd>⌘9</kbd> (Ctrl elsewhere) to pick the
  Nth model, <kbd>Esc</kbd> to close. A pick is kept on the thread and becomes the project's default for new threads. A running Claude agent switches
  model from the next message; a new effort applies the next time it starts.
- **While the agent works**, Send does what **Settings → Chat → Follow-up behavior** says: **Steer** (the default,
  as in T3 Code) sends the message into the running turn now (it stays part of that turn, inside its fold), and
  **Queue** holds it for when the turn ends. <kbd>⌘↩</kbd> (<kbd>Ctrl+↩</kbd>) does the other one; when your send
  shortcut already needs <kbd>⌘↩</kbd>, add <kbd>⇧</kbd>. Cursor and Antigravity can't steer, so they always queue, and a `/command`
  always waits for the turn to end. A queued message shows above the composer with **Sends when the agent
  finishes**, and goes as soon as the turn ends, in order. On it, **Send now** sends it into the running turn (a
  queued `/command` moves to the front instead), **Edit** puts it back in the composer (a draft there goes to the
  prompt stash first) and **×** removes it. <kbd>⇧⌘↩</kbd> (<kbd>Ctrl+Shift+↩</kbd>; on macOS also <kbd>⌃↩</kbd>)
  sends the oldest queued message now, and <kbd>⌥↑</kbd> (<kbd>Alt+↑</kbd>) at the start of the composer edits the
  newest. Stopping the agent pauses the queue: **Resume** above it (or sending a new message) continues it.
  Messages from another device or another agent are sent at once, as before.
- **When the composer is narrow** (the right panel open), the permission chip shows only its icon and the model chip
  only the model.
- **The strip under the composer** shows this machine's name, the account, **Local** or **Worktree** (before
  the first send it opens a menu: **Local checkout** runs in the project folder, **New worktree** in a new git worktree
  on its own branch), how many files changed (click it to open Changes, refreshed after each turn) and the current
  branch (before the first send, click it to switch or create a branch in a list that opens on the chip) (cut at its
  start when there's no room, so the end of the name shows; hover it for the whole name). The strip stays on one line:
  when it's narrow, the machine name shortens to its icon (hover it for the name) and the branch is cut to its
  end before the account or the checkout's word. When the folder has another branch checked out than the one the
  thread ran on (its sidebar row's), the branch shows in amber and its tooltip names the thread's. A side chat's strip leaves out
  the changes and the branch, which are its thread's and show in the thread's own strip.

The thread header is a breadcrumb (the project's name as the sidebar shows it / parent thread / title; hover it for
the folder's path) with the provider (**Claude** or **Codex**) and
the account it runs on. While a turn runs, **Working for 1m 12s** above the composer counts how long (while a new agent starts,
that line names its step, such as **Starting Claude…** or **Starting MCP servers (3)…**), and while the
composer is empty, Send turns into **Interrupt**, which stops the current turn (it shows **Stopping…** until the turn
ends; after 10 seconds without an answer it works again and **Force stop** appears). While an approval or plan waits,
**Interrupt** stays beside Send even with text typed. <kbd>⌘.</kbd> interrupts too.
An interrupted turn's reply is marked **(interrupted)** and the thread shows as **Interrupted** in the sidebar until
your next turn ends.
**Stop Agent** (command palette, or <kbd>⌥⌘.</kbd>) ends the agent; there is no Stop button. **Restart Agent Session**
(command palette) ends it too, so your next message resumes the same session in a new agent process that loads the
account's MCP servers, skills and plugins as they are now; while a turn runs it asks first. Both are in the palette
for the thread on screen wherever the focus is, a terminal tab included. Like Stop, it ends the
agent for everything else too: a parent agent can't message the thread any more. Threads are saved, and opening an old one and sending a follow-up resumes the
same session (Claude's `--resume`, or Codex's `thread/resume`). If the thread store can't save an event (a full disk,
another SkyeLab on the same data), the thread still shows it and says how many events weren't saved. SkyeLab retries every few seconds and with each new
event, and saves them in order once the store works again. Quitting before then loses them.
Switching to another page doesn't stop a thread's agent; **Stop** or quitting SkyeLab does. A thread whose turn was cut
off that way shows as **Interrupted** in the sidebar and its turn ends **Stopped after …**, also after a restart (a turn
still running when SkyeLab crashed shows as **Interrupted** too); send a follow-up to resume it, which clears the mark.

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
