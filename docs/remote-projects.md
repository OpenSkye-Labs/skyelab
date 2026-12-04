# Per-device scopes and remote Add project (protocol 1.11)

Part of [remote.md](remote.md).

**Scopes.** Each approved device (`approved_devices` in `settings.toml`) carries `scopes`: `operate_threads`,
`browse_folders`, `add_projects`, `terminal` (`skyelab_core::DeviceScope`). The daemon checks them for every call after
hello (`daemon/src/scopes.rs`), so a client never gates itself; a refusal is `not_permitted` naming the checkbox to tick
on the serving machine. `operate_threads` covers every call from before 1.11 (lists, events, start, send, interrupt,
answers, shelves, the shell and resources streams, forwards, delegate); the map is an exhaustive match, so a new call
doesn't compile until it names its scope. Pushes follow the same rule: without `operate_threads` a connection gets no
thread events, its shell and resources streams end at their next change, and its tunnels can't open. `terminal` is
stored and shown; remote terminals will check it. A thread's diff and files (`git` reads, 1.12) need both
`browse_folders` and `operate_threads`: [remote-changes.md](remote-changes.md).

- An approval written before 1.11 has no `scopes` and reads as `[operate_threads]`, what it could do then; a new Allow
  gets the same. Browse and add-project are opt-in per device. An unknown scope from a newer version grants nothing.
- An approval the daemon has no scopes for may do nothing (fail closed); a newly approved one gets the defaults.
- Scopes live beside the approval (node, key hash), not in it. Changing Browse folders, Add projects or Terminal
  applies to the device's next call without closing its connection. Run threads going off or back on closes it: the
  client reconnects and subscribes again, so its shell and resources streams stop and start with the scope. The daemon
  starts with the scopes in `Config.scopes`, and the app sends scopes before approvals (`remote/scopes.rs`), so no
  call runs under defaults a narrowed device doesn't have.
- Ticking a scope is saved first and applied only once saved. Unticking applies first, then saves; if the save fails,
  the error shows and the scope stays off, kept out of later saves too (as a failed Revoke is).

**`browse_folder { path }`** (`Reply::Folders`): the same parsing and listing as the local Add project page
(`skyelab_core::add_project`): `~/code/ap` lists `~/code`'s subfolders matching `ap`, folders only, never a hidden name
(even typed, unlike the local page), at most 200 of those it does list, each with its git branch and its Tab completion. The listed
folder is canonicalized (links followed) and `typed` is set when the whole path is a folder. Paths over 4096 bytes,
with NUL or with `..` are refused. The client keeps at most 200 entries and cleans every string
(`FolderListing::bounded`).

**Roots.** If this machine's accounts.toml can't be read, is missing or lists no account, no folder is shared: its
account dirs couldn't be denied, and nothing could be bound anyway.
Unlike the local picker, another device stays inside this machine's roots (`daemon/src/folders.rs`): its
home, each project's folder and each bound folder in its accounts.toml (its confirmed folder; a stale binding isn't a
root), all canonicalized. A folder outside them is `not_permitted` whether it exists or not, and a listed link that
points outside (`~/code/escape -> /etc`) is left out, since every entry is compared with links followed; a repo's
branch is read only when its git dir is reachable too (no hidden folder below the root but `.git` itself), from that checked git dir's `HEAD` opened without following a link (`O_NOFOLLOW`, and non-blocking so a FIFO can't stall it; on Windows a link there is refused before opening), and only when the opened handle is a regular file. Not covered: swapping a parent folder between the check and the read. That needs a local process with write access on the serving machine, which is outside the remote-device threat model. To reach a folder on another volume, bind it or add a
project there on that machine first. Nothing hidden below a root (`~/.ssh/`, `~/.claude-work/`) and nothing **denied**
is listed, browsed or added; the one exception is a project or bound folder this machine's owner set up that is
itself hidden (`~/.dotfiles` added here as a project): it is a root, so typing its path browses it, though it is
never listed by name and its own hidden subfolders stay out. Denied: SkyeLab's own config, data and cache dirs (release and debug; they hold the device keys, approvals,
scopes and accounts.toml), every account's config and gh dirs, and the platform app-data trees in home (`~/Library`,
`~/AppData`, `~/.config`, `~/.local`, `~/.cache`). A folder holding a denied one can't be added either, nor can home
itself (it would put every unbound folder there on one account), and neither is offered as "Add". Inside a hidden or
denied folder, existing and missing paths answer alike. A denied folder that doesn't exist yet (an account before its first login) is compared through its nearest existing parent with links followed, and on macOS and Windows regardless of case. The app checks again that the
folder still resolves to itself, and decides the account on accounts.toml as it writes it. A refusal sent back names
no path; the detail stays in that machine's log. The client drops a listed path that cleaning would change, rather than
send back a different one.

**`add_project { path, account_id? }`** (`Reply::ProjectAdded`): the path must start with `~` or `/` and name an
existing folder inside a root, which is canonicalized before the app sees it. The app then runs the local Add project path:
`bind_project` through `edit_accounts` (whose `binding_root` and `check_unclaimed` refuse the disk root and folders
another binding owns), then stores and lists the project without taking the window's page. The account
(`skyelab_core::remote_project::remote_binding`): required for an unbound folder and must be one of this machine's
accounts (no default, an unknown id is refused, the client never sends a config dir); a folder that already resolves
keeps its account, and a different id is refused: a remote device never rebinds. The id is the one this machine
publishes in its resources (1.9): an email-shaped id goes out keyed (`acct-…`) and the daemon maps it back with
`skyelab_core::published_id` before the app sees it; a raw email-shaped id is refused. The new project reaches every connected client through the shell stream (1.7).

**Older peers.** The client never sends either call to a machine older than 1.11: it fails at once with "update
SkyeLab on <machine>".

**The dialog.** With another machine connected, Add project first asks which machine (T3's choose-environment step);
this machine opens the usual page, another one a page whose path field lists that machine's folders through
`browse_folder`, then an account page listing that machine's accounts from its resources. The native folder dialog is
for this machine only (`workspace/add_project/remote.rs`).
