# The terminal drawer

Part of the [user guide](user-guide.md).

The status bar along the window's bottom holds the folder (its name; hover for the path, click to open it in your
editor), **Terminal** and **Devices**, which show and hide the terminal drawer and the Devices tab, and the sharing status.
The account is in each composer's footer. A hidden drawer leaves nothing behind it: **Terminal**, the header's button or <kbd>⌘J</kbd> brings
it back.

The drawer shows the terminals of the thread on screen: the ones opened with it, and those with no thread (a restored tab saved from a draft, a closed thread's) that started in its folder under its account. With no thread on screen, those with no thread follow the selected project the same way, and a linked machine's thread shows no local terminal. Another project's or account's terminals never show there; they keep running and come back with their own thread. Opening the drawer when the thread has no terminal starts a shell in its folder under its account. The drawer's tab bar has **Split right** (<kbd>⌘D</kbd>), **Split down** (<kbd>⇧⌘D</kbd>), **New terminal** (<kbd>⌥⌘T</kbd>) and **Close terminal** (<kbd>⌘W</kbd>, the active pane, ending its shell) buttons for the tab shown, and **Hide terminal** (<kbd>⌘J</kbd>), which puts the drawer away and keeps every shell running; a tab's **×** closes it. Right-clicking a terminal tab opens a menu with **Rename**, **Split right**, **Split down**, **New terminal**, **Close tab**, and **Close other tabs** (asking before closing busy shells when confirmation is enabled). Two unnamed tabs in the same folder that show together are numbered (`project`, `project 2`). In a terminal, <kbd>⇧⌘D</kbd> splits down; in a thread it starts dictation.
