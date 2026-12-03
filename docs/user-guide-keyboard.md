# SkyeLab user guide: keyboard

Part of the [user guide](user-guide.md).

**F6** and **Shift+F6** move the keyboard between the window's areas: the sidebar, the conversation, the message
input, the right panel, the terminal and the status bar (with no thread open, the page takes the conversation's place). Hidden areas
are skipped and it wraps around. The area you land on gets a ring until your next click. **Esc** outside a text field
goes back to the message input; in a terminal, Esc stays the shell's. F6 doesn't reach into a browser tab's page.

**Tab** and **Shift+Tab** move between controls, the status bar's last; one that sat scrolled out of view (in the conversation, a list, a
Settings page or a panel) scrolls into view with its ring, and the arrow keys do the same along a row of tabs. In a
conversation that follows its newest message, that scroll stops following and **Scroll to end** brings you back.
**Shift+Tab** from the message box goes into the conversation even while a reply is still arriving, to the nearest
control above; **Tab** from above goes in at its first message, and both walk messages scrolled out of view too. The
sidebar's thread list is one Tab stop, on the thread you last moved to (at first, the one you have open): **↓** and **↑** move between threads (↓ from the
search field goes in too), **Return** opens one, and the menu key or **Shift+F10** opens its menu. After you answer a
permission request or close a sheet, the keyboard goes back to the message box, or to the Deny button of the next request waiting (so a second Return can only refuse it). While a sheet, Settings or a dialog is
open, keys never reach what is under it: a key pressed outside it moves the keyboard into it instead. In the Changes
panel, the file list and the diff are one Tab stop each: **↑** and **↓** move, **←** and **→** fold and open folders,
and **Return** or **Space** shows a file or starts a comment on the line. With VoiceOver or another screen reader, **Show menu** (VO+Shift+M) on a message (a long one too), a
terminal or panel tab, or a text field opens the same menu as a right-click. A control's ring stays while you move
the mouse and goes at your next click. Devices or Sharing opened from the status bar, and Changes opened from the
message box's changes button, take the keyboard (Sharing lands on its switch, which only a press after landing
turns on); the Open Changes key used while typing leaves you in the message box.

**⌘F** (Ctrl+F) finds in whatever has the keyboard: a thread or a side chat, the Changes diff, a file preview or a
browser tab. **Enter** / **Shift+Enter** step through the matches and **Esc** closes the bar.

**Settings → Keybindings** lists every action with the keys that run it now, grouped by area (Composer, Timeline, Sidebar,
Panels, Terminal, Navigation, Accounts, Machines & sharing, App), bound actions first in each (search by name or key
across every area),
and where each key works in words (**in voice input**). Hover an action's name for its ID (`skyelab::CancelDictation`)
and a place for its raw context, the names `keybindings.toml` takes.
**Open keybindings file** opens `keybindings.toml` in SkyeLab's config folder (`~/Library/Application Support/skyelab`
on macOS, `~/.config/skyelab` on Linux), creating it with a commented example. Each rule names a key, an action and,
optionally, where it applies:

```toml
[[binding]]
key = "cmd-shift-t"      # modifiers joined with -: cmd, ctrl, alt, shift; secondary = cmd on macOS, ctrl elsewhere
action = "NewTerminal"   # an action's name from that list; "none" frees the key
context = "Workspace"    # optional: Workspace (the default, the whole window), Thread, Terminal, Settings, ...
```

The built-in keys stay; your rules go on top and win where they share a key. A rule only applies where its context
is: one in `Terminal` works only with a terminal focused, and a text field's own keys still win inside it. Saved
changes apply within a second, no restart. A rule SkyeLab can't use (an unknown action, a bad key, or a context
that is misspelled or one no built-in key uses) is skipped and shown once in a notice and on the Settings page, with its line number; the rest of the file still loads.
The palette and the Welcome page show the keys in effect.
