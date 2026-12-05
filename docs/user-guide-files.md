# Files

Shortcuts are shown for macOS. On Linux and Windows, use <kbd>Ctrl</kbd> for <kbd>⌘</kbd>.

Each of these works on the shown thread's folder (its worktree, if it has one), or the project's folder when no
thread is open. Nothing outside that folder is listed, searched or shown: paths are checked after resolving symlinks,
and the search never follows a symlink. They aren't available while the window shows another machine.

- **Files**: the right panel's **Open a surface** → Files (<kbd>F</kbd>), or **Files** in the palette. A tab with
  the folder as a tree: folders first, then files, each sorted by name. Click a folder (or <kbd>→</kbd> /
  <kbd>←</kbd>) to open or close it; click a file (or <kbd>↩</kbd>) to open it in the same tab. On a panel too
  narrow for both (under about 645 pt, the default included) the file takes the whole tab, so its lines don't wrap;
  **Show file tree** in the file's header (the panel button) brings the tree back as a column on the right, and
  **Hide file tree** puts it away again. On a wider panel the tree shows beside the file by itself, 224 pt wide at
  first, narrowing to 160 pt so the file keeps at least 256 pt; drag the line between them, or focus it and press
  <kbd>←</kbd> / <kbd>→</kbd>, to resize the column. **Close preview** in the file's header (**Back to files**, at
  its start, when the file has the whole tab) returns to the tree alone; unsaved edits there ask first, as in the Preview tab. <kbd>↑</kbd> /
  <kbd>↓</kbd> move, and typing the start of a name jumps to it. The `.git` folder and files git ignores aren't
  listed; dotfiles are. Files git sees as changed are marked **M** (modified), **A** (added), **U** (untracked) or a
  red **!** (a merge conflict), and a dot marks a folder holding changes. A folder is read only when you open it, and
  lists at most 5,000 entries. The tree updates by itself when files change on disk, keeping what is open and where
  you scrolled, and follows the thread you show. A symlink shows as a link: it never opens as a folder, and opening
  one previews its target only when that is inside the folder.
  The header has **Refresh** (read the open folders again), a **Filter files** field and **Expand all** /
  **Collapse all**. The filter shows only the rows whose own name matches (ignoring case; with several words, every
  word must be somewhere in the path), the matched letters marked, plus the folders above them. Matching files come
  first, with their folders open; a folder that matches by its own name shows closed and lists none of its other
  files, and opening it under the filter shows what is in it. At most 5,000 match, the files first ("More matches. Refine the filter." when there are more); clear it to get the tree back
  as it was. Expand all opens every folder as it is read, up to 500 folders, leaving closed a folder too big to list
  in full. A file shown in the Preview tab (from Go to File, Search or a link) is selected in the tree, its folders
  opened and the tree scrolled to it.
  Right-click a row (or select it and press <kbd>⇧F10</kbd>; the row is ringed while its menu is open) for **Open in preview**, **Copy path**, **Copy relative
  path**, **Reveal in Finder** (File Explorer on Windows, the file manager on Linux) and **Add to prompt**, which puts
  `@path` in the shown thread's composer, as picking the file from its <kbd>@</kbd> menu does. Dragging a row onto the
  composer does the same.
- **Go to File** (<kbd>⌘P</kbd>): type a few letters of a file's name or path. It lists the files git tracks plus new
  files that aren't ignored (a folder that isn't a git repo lists its files, skipping ignored ones), at most 200 rows.
  <kbd>↩</kbd> opens the file in the Preview tab; <kbd>⌘↩</kbd> opens it in your editor. In a terminal on Linux and
  Windows, <kbd>Ctrl+P</kbd> stays the shell's; use the palette there.
- **Search in Files** (<kbd>⇧⌘F</kbd>, or **Search** (<kbd>/</kbd>) in Open a surface): a **Search** tab in the right panel. Type to search file contents as plain text
  (case-insensitive unless you type a capital). Matches are grouped by file with their line numbers, up to 500 lines
  ("500+" when there are more). Dotfiles are searched (not the `.git` folder); binary files, ignored files and files over 2 MB are skipped. Click a match to open the
  file at that line.
- **Preview**: a tab with line numbers and syntax highlighting, scrolled to the line asked for. Images show
  as images (an SVG shows as its text, since drawing one can load files from elsewhere); a binary file or a file over
  2 MB (images: 16 MB) shows a note instead. The button at the top right opens the file in your editor. One Preview
  tab is reused for each file you open. Click an image to view it large (zoom, <kbd>Esc</kbd> closes).
  <kbd>⌘F</kbd> in a text preview opens the find bar over the file: it counts the matches (**2/7**, ignoring case),
  marks them in the text, and <kbd>↩</kbd> / <kbd>⇧↩</kbd> go to the next and previous one, wrapping around.
  <kbd>Esc</kbd> closes it.
- **Editing in the Preview**: a text file opens read-only. The pencil button in its header turns editing on;
  <kbd>⌘S</kbd> saves, and a dot after the file's name (in the header and on the tab) means there are unsaved edits.
  <kbd>Esc</kbd> or the pencil again stops editing. With unsaved edits, stopping, opening another file in the tab,
  closing the tab or closing the window first asks **Save**, **Discard** or **Cancel**, and quitting lists the file.
  Find (<kbd>⌘F</kbd>) works while editing. Saves only write files inside the thread's folder (a symlink pointing
  outside it is refused) and keep the file's permissions. When the file changes on disk (the agent or git wrote it)
  and the Preview holds no unsaved edits, it shows the new text by itself, the caret and the scroll where they were.
  With unsaved edits it keeps them and says so: **Reload** shows the file as it is now and drops your edits,
  **Overwrite** saves your edits over it (a save over a changed file writes nothing until you pick one). When the file is deleted, it says **This file was deleted.** with **Close file**; a save never recreates it, so copy unsaved edits out first. Images, binary files and files over 2 MB can't be edited.

File paths in the agent's replies open in the Preview tab too; see [What the timeline shows](user-guide-using-threads.md#what-the-timeline-shows).
