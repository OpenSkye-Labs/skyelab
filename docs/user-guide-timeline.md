# The thread timeline

What a thread shows while its agent works, and the tools for reading it back. Back to the [user guide](user-guide.md).

## Rows

- The timeline follows the newest rows, so streamed text and a plan or question waiting for you stay in view. While
  the agent works it glides along with the reply instead of jumping a line at a time. Scroll up to read back and it
  stays where you are; **Scroll to end** (centered just above the message box) glides you back, and scrolling back to the
  end or sending a message follows again. An opened thread starts at its end.
- When a turn ends and its work folds into "Worked for…", the reply you are reading stays where it is. Opening a
  tool row near the bottom glides its output into view. A question or approval card fades in above the message box.
  With Reduce Motion on (macOS Accessibility, or Settings → Appearance → Motion) all of these are instant.
- The message box floats over the bottom of the timeline: the text runs under it and fades out just above it, and
  at the end the last line rests above the box and any approval card. The top of the timeline fades under the header
  the same way. Clicking anywhere around the prompt in the message box puts the cursor in it.
- Text and thinking stream in as the agent writes. Each new paragraph, list item or code block fades in once (600 ms,
  as in T3 Code), and words added to a paragraph already shown appear at once. A reply that arrives all at once fades
  in the same way. Thinking is a **Thought** row, its first line as plain text; click it to read it. Thinking the
  agent didn't show (an empty block) leaves no row.
  Complete blocks are saved. Text a turn cut off (Stop, Interrupt, a crash) is saved as far as it got and marked
  with a **Run interrupted** line, also when the agent sent the cut-off text as a complete message, so a reopened
  thread still shows it. On the thread's last turn, **Retry** on that line sends its message again.
- A thin centered line marks a change in the thread's life: **Context compacted 27k → 1.2k tokens** when the agent
  compacted its context (Codex says only **Context compacted**), **Opus 5.5 → Sonnet 5.5** (or **High → Low**) before
  the first turn on another model or effort, naming only what changed, and **Forked from conversation** under the history a
  fork copied.
- The agent's todo list (Claude's `TodoWrite`, Codex's plan) is one checklist per turn that updates in place.
- Edits (`Edit`, `Write`, `MultiEdit`) show their diff inline, colored by the file's language: added and removed
  lines are tinted, and unchanged lines away from a change fold into **N unchanged lines** (click to show them). A long
  diff shows its first 16 rows; **Show all** shows up to 400 (the rest is in the Changes tab). A line too long for the card wraps onto the next line,
  as in T3 Code, so none of it is hidden. Click the file name to open it in the Changes tab. A
  finished Claude edit numbers its lines where they sit in the file, from the result Claude sends back; when that
  place isn't certain (a replace-all, a MultiEdit, another agent's edit, an edit saved by an older SkyeLab) it shows no
  numbers rather than wrong ones. A Write counts from 1, as the new file does. While an edit waits for your approval,
  its row is only its header: the approval card shows the change.
- A call the agent sent after one that waits for your approval reads **queued** with a grey clock until it starts:
  the agent runs it only after your answer (and may ask about it in turn). **running** with a spinner means it runs.
- File paths in the agent's text open in the **Preview** tab at their line: markdown links (`[a.rs](src/a.rs:12)`),
  `path:line` text (`src/a.rs:12`) and code spans naming a file (`` `src/a.rs` ``), bold or not. Only files that exist
  inside the thread's folder become links: a path outside it, a folder, a file not written yet, a type name like
  `` `NodeJS.ProcessEnv` `` or a bare name that only exists in a subfolder stays plain text (a markdown link to a
  missing file keeps just its label). Web links open in your browser, and nothing else opens.
- A tool row names the file it reads or changes relative to the thread's folder (`src/server.ts`, `~/…` outside
  it); hover it for the full path.
- Shell commands show as `$ command` with how they ended (`exit 1`, `failed`); click one for its output.
- Messages and code blocks have copy buttons. Under a reply, Copy, the time the turn ended and Fork show while you
  hover the reply or Tab onto them; under your own message, its time and Copy show the same way. A long message of
  yours folds to a few lines with **Show full message** (and **Show less**). A turn that ended without any answer
  says *(empty response)*.
- A code block's header names its file when the fence gives one (` ```rust src/main.rs ` or `title="…"`), else its
  language. **Wrap lines** (on by default) turns wrapping off for that block: long lines then stay on one row and the
  block scrolls sideways.
- A table in a reply has a copy button under its right edge: **Copy as Markdown**, **Copy as TSV** (pastes into a
  spreadsheet as cells) or **Copy as HTML** (pastes into mail, docs and wikis as a real table; apps that take only
  text get the TSV).
- A ```` ```mermaid ```` block in a reply draws as a diagram once the block is complete (while it streams you see its
  source). The code icon in its corner shows the source, the diagram icon brings the drawing back, and copy copies the
  source. A diagram SkyeLab can't draw (bad syntax, over 16 KB, or too big to read) shows its source with the reason.
  Diagrams never load images or links.
- **Visual replies.** Ask for a chart, diagram or mockup ("show this as a chart") and the agent can answer with a page
  of its own (SkyeLab's `html_render` tool). It shows in the thread as a card with the page's title and a picture of
  the page, in your theme's colors; it is drawn again when you switch light and dark or change **Card width** in
  **Settings → Chat → Visual replies** (**Standard** 728 px, **Wide** 960 px, or **Full** up to 1280 px or the
  available width, clamped to 240–1600 px). Click the picture or the expand
  button to open the live page over the window (scripts run in it); **×** or a click outside closes it. The page is
  sandboxed: it can't reach your files, SkyeLab or your browser's cookies, can't send requests, and its links don't
  open. It may load scripts, styles and fonts only from the `https` hosts in **Settings → Chat → Visual replies**
  (by default `cdnjs.cloudflare.com`, `cdn.jsdelivr.net` and `unpkg.com`); images and media never load from the
  network, so the agent puts them in the page. Add a host there (`cdn.example.com`, or `*.example.com` for its
  subdomains), remove one, or reset the list. Local names, IP addresses and anything that isn't https are refused.
  When a page was refused a host, its card lists it with **Allow <host>**: that asks you first, and only your
  **Allow** adds it. An agent can never add one itself. The page is saved with the
  thread, so it is there when you reopen it. When no picture can be taken (Linux is untested so far), the card says so
  and the expand button still opens the page.
- A finished turn folds its work (tool calls, thinking, the text in between) under one line above the reply:
  **Worked for 3m 14s ›** (whole seconds under a minute: **Worked for 42s**) followed, fainter, by that turn's own tokens and cost (**12.3k in · 175 out · $0.0421**;
  no token counts when the agent reported none, as Claude does for a turn you stopped). Click
  it to open the work in a box under the line (it scrolls once it is taller than about 18 lines), or to fold it again. A
  turn with nothing to fold shows the same line above its reply, without the chevron. While a turn runs, its work folds
  as it goes into one live row naming the latest call (**Bash cargo test**), its sparkle breathing; click it to watch the
  calls in the same box. A turn that failed or that you stopped folds too, its line reading **Stopped after 12.4s** in
  grey or **Failed after 12.4s** in red. A turn whose agent quit with no result isn't folded. A turn you stopped
  never shows the failure banner, even when the agent reports the stop as an error; an error that isn't a stop does.
  In a Claude thread, a message whose turn you stopped before the agent answered anything reads **Not delivered** in
  red under it: Claude drops such a message, so its session never had it. **Send again** sends the same text, as
  typing it would (into the running turn when one runs).
- When the account hits its usage limit, the sidebar shows **Limited** and a one-line banner docks above the composer:
  **Usage limit reached · Resets tomorrow at 2:10 AM** (**Reset passed** once it has). The timeline keeps a quiet
  history line for it, in the same words and your local time zone: **Usage limit reached. Retry after tomorrow at
  2:10 AM (Asia/Manila).** (just **Usage limit reached.** when the agent didn't say when it resets). The line stays as a
  record; the banner and **Limited** go once a turn succeeds again. The banner has two actions:
  - **Resume at reset** continues the thread by itself once, at the reset: it sends **Continue where you left off.** in
    the same session, under the thread's own account and permission mode (never another account; if the folder is now
    bound elsewhere, the resume is refused as a typed message would be). It then reads **Cancel auto-resume**, and the
    banner says **Resumes …**. The schedule is saved, so it survives a restart; it is dropped when you send anything
    first, or archive or delete the thread. Once the reset has passed the button reads **Resume now** and sends at once.
  - **Snooze until reset** snoozes the thread until the reset, like the sidebar's Snooze, and then reads **Wake now**.
    Once the reset has passed it is refused with a message.

  A thread on another machine shows the limit (the row and **Limited**) but not these actions.
- If a Claude thread's earlier session can't be found when you continue it (its history was deleted, or it ran under
  another config dir), the thread says so and runs your message in a new session. A Codex thread shows the failure.
- A subagent (Claude's **Agent** or **Task** tool) is one card: **Subagent · general-purpose**, what it was asked,
  and **Running · 4s**, **Done · 1m 02s** or **Failed**. While it runs, the line under it says what it is doing now.
  Click the card to open the subagent's own timeline in a right-panel tab (**Subagent · Explore**): what it was asked,
  the tool calls it made (a subagent's own subagents roll up into the same card), what it is doing now and its final
  report, updating while it runs. It is read-only, and one tab is reused for the card you clicked last; it closes when
  you switch threads. The card's chevron (**Calls in place**) still opens the calls and report inside the card. A
  thread on another machine opens them in the card. Its calls never show as the thread's own rows.
- Images the agent read with a tool (Claude's or Cursor's **Read** of a PNG, JPEG, GIF, WebP or BMP file) show as
  thumbnails under that stretch of work, each once, whether the work is folded or not; a click opens one large. Only
  files in the thread's own folder are shown, under the same size limits as other previews; a thread on another
  machine shows none.

## Files each turn changed

Under a finished turn's reply, a card says **3 changed files +12 −4**. Click it for the file list; click a file, or
**Open turn N diff**, to open the Changes tab on that turn, scrolled to the file. The list comes from the turn's
checkpoint (the same diff as the Changes tab's **Turn N** scope), so it needs a folder in a git repo. If a turn ended
without a result (a crash, a session that had to start over), the turn numbers no longer line up and the cards stay
hidden rather than list another turn's files; the Changes tab's turn chips still work. A side chat's turns never
show the card: it edits nothing, and the folder's changes while it answers are the main thread's (or yours).

When another thread ran a turn in the same repo at the same time (the same folder or another folder of that repo, but
not another worktree), the turn's checkpoint also holds that thread's edits. Such a turn lists only the files its own
edit tools wrote (Edit, Write, MultiEdit, NotebookEdit, a Codex patch). A file the other thread's edit tools also
wrote says **also edited by another thread** instead of counts, since its diff can hold both threads' changes. The
rest is one line, **N other files changed while another thread worked in this folder**, and isn't listed: SkyeLab
can't tell which thread changed them. That includes files this thread changed through a shell command, and every
file a Cursor or other ACP agent changed. A turn that ran alone lists everything, as before.

Limits: SkyeLab only sees threads running in this copy of the app. Another SkyeLab build, an agent in a terminal, or a
background command a thread left running can still change files during a turn without the turn noticing, and a
shell command the other thread ran inside one of this turn's own files isn't flagged.

## When a turn fails

If the last turn failed (an error result, or the agent exited and wrote why to stderr), a red banner over the composer
says what went wrong:

- **Retry** sends the same prompt again (attachments aren't resent).
- **View output** opens the agent's stderr row in the timeline and scrolls to it.
- **×** closes the banner until another turn fails.

When the agent says its account isn't signed in ("Not logged in", a 401), the banner says **Account Work isn't signed
in**. **Log in** opens a terminal tab that signs that same account in (`claude auth login` or `codex login`, with the
account's own config folder); when it finishes, press **Retry**. **Open Settings** goes to Settings → Providers.
SkyeLab never retries under another account: the folder's binding decides.
Stopping a turn yourself (Stop, Interrupt) shows no banner.

## Minimap

A thread with two or more of your messages gets a thin rail at the left edge of the timeline: one horizontal tick per
prompt, top to bottom.

- **Where you are:** The tick for the turn at the top of the timeline stays brighter than the rest and updates as you
  scroll.
- **Hover preview:** Moving the pointer over the rail widens the hovered tick and its neighbours (a subtle fisheye) and
  shows a floating card with that turn's prompt and a plain-text excerpt of its last reply.
- **Smooth jump:** Click any tick to smoothly scroll that prompt to the top of the timeline. Scrolling manually cancels
  an in-flight jump immediately.
- **Long threads:** Threads with more than 64 prompts sample up to 64 evenly spaced ticks along the rail while always
  keeping the current and hovered turns represented, so scrolling and streaming stay fast.
- **Narrow windows:** When the timeline is too narrow to leave a gutter left of the chat column (for example, with side
  panels open), the rail stays hidden until the pointer moves over the left edge, so ticks never sit over text.

## Find in thread

**⌘F** (Ctrl+F elsewhere) in a thread opens a find bar above the timeline, on the right. It counts every match of what you
type, ignoring case, in prompts, replies, thinking, tool calls and their output, and subagent cards (**2/7**). **Enter**
goes to the next match and **Shift+Enter** to the previous one, wrapping around; the timeline scrolls to it, and a
folded turn or a closed tool row opens when the match is inside it. In your messages and the agent's replies the
matched words are marked, the current one more strongly; other rows with a match (tool calls, thinking) are tinted. **Esc** or **×** closes the bar and returns to the prompt.
A side chat has its own: press **⌘F** in it to find in the side chat, not the thread beside it.
