# Permissions, questions and plans

## Permissions

The last chip in the strip under the composer (**Full access** on a new thread) shows what the thread's agent may do
without asking. Press it for the **Permissions** popover: the four modes as a row of icons, the picked one filled,
with its name and one line saying what it does under them. Press an icon to switch (each icon names itself on hover;
from the keyboard, the popover opens on the picked mode, <kbd>←</kbd> <kbd>→</kbd> move and <kbd>Enter</kbd> picks).
**Full access** shows in the warning color and always says its name; with little room the other modes show only
their icon. Another machine's thread offers only that machine's modes (never Full access).

- **Ask**: it asks before anything its own rules don't already allow.
- **Plan**: it reads and plans only, with no edits or commands (for Codex, its Plan mode in a read-only sandbox).
- **Accept edits**: file edits in the folder go ahead; anything else asks. (For Codex this is the same as Ask: its
  sandbox already lets it edit in the folder without asking.)
- **Full access**: nothing asks. A Codex agent also leaves its sandbox,
  so it can write outside the folder and use the network. Switching a thread to it from another mode asks you to
  confirm first.

**New threads start in Full access** on a new install, as in T3 Code: the first launch saves Full access as
**Settings → Chat → Default permissions**. To change it (Ask, Plan or Accept edits), pick another mode there (for all
projects, or for one in **Applying settings for**). An install from before this change keeps what it had: its pick,
or Ask when it had none. **Restore defaults** on the Chat page sets Full access again. The mode each existing thread
saved never changes.
Some threads keep their own rule: a side chat is always Plan; a scheduled task uses the mode saved on it (Full access
needs the task's own confirm); a thread an agent starts with `start_thread` starts in Ask (Plan when that project's
default is Plan), never Full access. A fork, a hand-off and a thread started from your phone or another machine start
in your new-thread default.

The mode is saved with the thread and used every time its agent starts or resumes. Changing it while the agent runs
applies at once for Claude and from the next turn for Codex. Claude takes Full access only when it starts: switching a
running Claude thread to Full access saves the choice and says so; stop it (**Stop Agent**) and send a message to
continue in Full access.

When the agent asks, a **Waiting for approval** card docks on top of the composer, so it never scrolls out of view
(in the timeline, the call's own row says **waiting for approval**, and once answered what was decided, so each ask
is one row; an ask with no call row before it in its turn keeps a one-line **Waiting for your answer below** row). The card shows with the tool and what it wants to do (the
command, or the file, relative to the thread's folder (`~/…` outside it); for a plain shell command, the command
once (its first 20 lines, each up to 2,000 characters, in a box that scrolls; **View all** shows the rest), and the agent's own description of it under the command, with
its timeout or **runs in the background** in words; for a file
write its line count and first 20 lines, and for an edit its diff, colored by the file's language with every long
line wrapped whole (a line between a MultiEdit's edits), its lines numbered where they sit in the file (an edit whose
place SkyeLab can't tell for sure, such as a MultiEdit, a replace-all or a file outside the folder, shows no numbers); when the
card shows only a part (the diff is taller than its box, or past its first 20 lines), a fade marks the cut and the line
above the answers says so, for example **12 more lines not shown**, with **View all**, which opens the whole change,
every line, in a read-only diff (a change that fits shows neither); for anything
else, or text with hidden or control characters, the input it sent as JSON. The same holds for commands and other asks:
when a long command or the JSON doesn't fit its box or its first 20 lines, a fade and **N more lines not shown** with
**View all** say so, and View all opens all of it as numbered lines), and the agent waits until you answer: **Allow once**, **Allow for this thread** (as its tooltip says: a command
allows only that exact command again, for Claude and Codex alike; any other call allows calls like it (Claude's own
suggested rule, or the tool when it has none); while this agent runs, and after a resume it asks again), for a Codex command also
**Allow "cargo test …" for this thread** (any one plain command starting with those words, the first two to start, by
the same rules as a project prefix below: never one that chains, pipes, substitutes or redirects, never a shell or
interpreter; while this agent runs, and not in Plan mode; its row then says **Allowed for this thread** and the rule),
**Allow for this project** (below) or **Deny** (to stop the whole turn instead, use the composer's **Interrupt**). Afterwards the call's row
says what was decided.
When the input holds hidden characters (below), the card says so in a warning line, shows them as tokens such as
`⟪RLO⟫`, and offers only **Allow once** and **Deny**: no thread or project allow.
An ask the agent withdraws (an interrupt, its turn ended, or the agent stopped) shows **Withdrawn**. Sending a message instead declines the ask and redirects the agent (the composer says so). A request in a thread whose agent has
stopped can't be answered; send a message to continue. Another machine viewing the thread, and the mobile app, show
the same card and can answer it.

### Allow for this project

**Allow for this project** is offered for shell commands (Claude's Bash, Codex's shell), file edits and writes
(Edit, Write, MultiEdit, NotebookEdit) and MCP tools. It opens a dialog that shows the rule before anything is saved:

- A command: **This exact command**, or **Commands starting with** and the words to match (the first two words to
  start; edit them). A prefix rule matches one plain command with any arguments after those words, never one that
  chains (`;`, `&&`, `||`), pipes, substitutes (`$( )`, backticks), redirects or spans lines; such a command can only
  be allowed exactly. A prefix can't start with a shell or another program that runs whatever it is given (`bash`,
  `env`, `sudo`, `python`, `node`, `find`, …) or end in a flag; allow those exactly.
- A file: a path relative to the thread's folder, the file itself to start. Widen it with `*` (within one folder) or
  `**` (across folders), like `src/**`. It can't reach outside the project (no `..`, no absolute paths, no symlinks
  out), and never covers `.git` or agent and editor settings (`.claude`, `.mcp.json`, `.vscode`, …).
- An MCP tool: every call to that one tool.

**Save rule and allow** saves it and allows the waiting call (the rule must cover it). From then on, a matching ask
in this project, under the account the folder is bound to, is allowed without asking, and its row says **Allowed by
project rule** and which one. A call that asks to leave the sandbox is never allowed by a rule. Rules live in SkyeLab, per project and per account: never in the repo, never in the
account's Claude or Codex settings, and SkyeLab still ignores a repo's own `.claude/settings*.json`. They don't apply
in Plan mode or in a side chat. In Full access nothing asks, so rules don't come into it.

A call whose input holds a hidden character (below) never matches a rule: it always asks.

To see, edit or remove them, open **Settings → Chat** and pick the project in **Applying settings for**: its
**Permission rules** list the bound account's rules, each with **Edit** (the pattern, checked like a new rule) and
**Remove**.

When a turn fails, or the agent exits with an error, what it wrote to stderr (the last 64 KiB) shows as an
**Agent output** row; click it to open it.

### Hidden characters

Some invisible characters change how text reads: bidi controls (U+202A–U+202E, U+2066–U+2069, and the marks U+200E,
U+200F, U+061C) can make a command ending in `.exe` read as one ending in `.png` (`abc`, U+202E, `def-gnp.exe` shows as `abcexe.png-fed`), and zero-width ones hide between letters.
SkyeLab draws each as a visible token, such as `⟪RLO⟫`, `⟪LRI⟫`, `⟪RLM⟫`, `⟪ZWSP⟫` or `⟪U+FEFF⟫`, everywhere an agent's
or a tool's text shows: tool and command rows, approval cards, replies (also a `&#x202E;` reference), your own
messages, file paths and thread titles. Copying takes the tokens too, so what you paste is what you read. Arabic and
Hebrew text, emoji and the joiners Persian and Indic words use are drawn as they are.

In every mode but Full access, a Claude agent asks before any tool call whose input holds a hidden character, even a
command it would run without asking (`echo`, `ls`) or one an earlier **Allow for this thread** covers. SkyeLab adds a
check that runs before each tool call (its own program, `skyelab --pre-tool-hook`, passed with that agent's launch
only; your account's settings files are never changed). In **Full access** nothing asks, by your choice, so the check
stays quiet. If your Claude account's settings turn off all hooks (`disableAllHooks`), this check is off too. On
Windows the check runs through Git Bash, as Claude runs its hooks there; it is not verified on Windows yet.

In every mode but Full access, a **Codex** agent asks before such a call too: a command, an `apply_patch` edit or an
MCP tool call. In **Full access** nothing asks, as for Claude. Codex can't be told to ask, so SkyeLab's check (`skyelab --codex-pre-tool-hook`, passed with that
launch only) holds the call while the card waits. **Allow once** lets it run; **Deny**, no answer within an hour, or
the agent stopping blocks it, and Codex tells the model it was blocked. If Codex doesn't list the check as turned on,
the thread doesn't start: update Codex. An MCP tool's own *name* reaches the check already rewritten by Codex, so a
hidden character there isn't caught. On Windows the check can't ask yet, so it blocks every such call.

A **Cursor** agent can't be asked before a tool runs. When Cursor starts a call whose input holds a hidden character,
SkyeLab stops the turn at once, and the turn ends with an error that shows the call (escaped) and says it **may
already have run**: check what it did. In **Full access** nothing stops: the call shows with a warning row (escaped)
and the turn goes on. See [#131](https://github.com/OpenSkye-Labs/skyelab/issues/131).

## Questions and plans

When the agent asks you something (Claude's `AskUserQuestion`, Codex's user-input request), the question docks on top of
the composer, one at a time, as T3 shows it: its label, **1/2** when there are several (click the label row to fold
the panel), the question, then its options numbered 1 to 9, one line each with its description beside it (one choice,
or a box for each when you can pick several). The panel stays compact: past a quarter of the window its options
scroll, so the thread above it, a plan's **Approve** included, keeps its room.
When a question docks it takes the keyboard, unless you are typing in the composer: press an option's number
(1–9) or click it to pick it, and a one-choice question then moves on to the next; <kbd>↑</kbd>/<kbd>↓</kbd> move a
one-choice pick and <kbd>↩</kbd> is Next question or Submit. Typing a letter starts your own answer in the composer, <kbd>Esc</kbd> goes back
to the composer, and <kbd>⌘⇧A</kbd> (<kbd>Ctrl+Shift+A</kbd> elsewhere) returns to the question. Whatever you type in the composer is that question's own answer and replaces the picks (leave it blank to use
the selected option). **Next question** stays disabled until the question has an answer (a pick, text or a file).
**Next question** (<kbd>⌘↩</kbd>) goes to the next question and **Submit answers** (**Submit
answer** for a single question) on the last one sends them all; for half a second after a pick moved the question on,
the button ignores clicks, so a click aimed at Next doesn't submit the next question unanswered;
× skips the question. The paperclip in the panel's header (**Attach files**) adds files to that answer (up to 100 in all; × drops one): the
agent gets their paths with your answer and reads them with its own tools. A file alone answers a question. Attaching
is offered only on the machine that runs the thread. In Plan mode, when the agent is ready it shows a
**Proposed plan** card, marked **Waiting for approval** (the "Working for" line stops while it waits, and the wait
isn't counted). The card is titled by the plan's first heading (**Proposed plan** when it has none), and its **…**
menu offers **Copy to clipboard**, **Download as markdown** (a save dialog, named from the title) and, on the machine
that runs the thread, **Save to workspace**: the plan as a new `.md` file in the thread's folder, named from the title.
A file of that name already there is replaced only after you confirm. A long plan shows its start with **Expand plan** (and **Collapse plan** once open). **Approve** lets it start (the thread switches to Ask, so edits still ask first) and **Keep
planning** tells it to keep refining. Antigravity writes its plan to a `plan.md` of its own and ends its turn, and
Codex (asked for its own Plan mode) ends its turn on a proposed plan: the same card shows that plan (for Antigravity,
taken from what it wrote, never read from its folder; its `plan.md` link scrolls to the card), and **Approve**
switches to Ask and sends "The plan is approved. Implement it now." Approving from another machine's view does the
same, and the question card there can only be read.
