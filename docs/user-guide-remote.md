# SkyeLab user guide: other machines

Part of the [user guide](user-guide.md).

## Sharing this machine over Tailscale

You can drive this machine's projects and threads from your other devices. Its agents keep running here, on its
own accounts.

### One-time tailnet setup

1. Install Tailscale on each machine and sign in with the same user.
2. In the Tailscale admin console, open **DNS** (<https://login.tailscale.com/admin/dns>) and turn on **MagicDNS**
   and **HTTPS Certificates**. SkyeLab only speaks `wss://` with the machine's Tailscale certificate, so sharing
   won't start without them. Turning on HTTPS certificates publishes your machine names in the public Certificate
   Transparency logs (names only, not addresses).
3. Recommended: in **Access controls**, limit the port to your own devices:

   ```jsonc
   {
     "grants": [
       { "src": ["autogroup:member"], "dst": ["autogroup:self"], "ip": ["tcp:7287"] }
     ]
   }
   ```

### Turn sharing on

Click **Not sharing** in the status bar to open Settings at **Sharing**, then turn on **Share this machine on my tailnet**.
The status bar then reads **● Sharing**, or **Sharing failed** when it couldn't start (Tailscale not installed, not
running, logged out, or no certificate). Hover it for the details: the machine's address and port and the
certificate's expiry date, or why it failed. The bar keeps the address out of sight on a shared screen.
Settings → Sharing & access and Machines → This machine show the same short state as a pill, with those details
on the line under it.

Only your own devices can connect: same Tailscale user, not tagged, and not this machine. Each one must also be
allowed here once:

- The first time a device connects, the status bar reads **Device waiting** (hover for **<device> (<you>) wants to connect**), and Settings → Sharing & access
  lists it under **Waiting for approval** with a code of four groups of four characters. The device shows the same code. Click
  **Allow** only if the codes match; any program on one of your devices can ask, and a different code means it isn't
  the app you just opened. **Deny** turns it down until sharing restarts here.
- Allowed devices are listed under **Allowed devices** (saved in `settings.toml`). **Revoke** closes its connection
  at once and forgets it; it has to ask again.
- An approval is for one SkyeLab install on one machine. A reinstall, or another app on the same machine, asks again.
- Under each allowed device, checkboxes say what it may do here: **Run threads** (everything below), **Browse
  folders**, **Add projects** and **Terminal**. A new device, and every device allowed before these existed, gets
  **Run threads** only; tick the others per device. A change applies to its next request; turning **Run threads** off
  or on also reconnects that device.

Connected devices are listed in Settings → Sharing & access, each with a **Disconnect** button, which closes the connection at once.
A connected device can list projects and threads, start a thread in an existing project, send follow-ups (with a
model, effort and permission mode this machine offers, and images or text files up to 4 MB in all), interrupt, answer a permission request, answer an agent's questions and approve or reject its plan (approving moves the
thread out of Plan mode here, as a click does). Each is answered once the agent took it, or with why it couldn't
(within 20 seconds). It can't turn on Full access (only this machine can). With **Browse folders** and **Add projects** ticked it can also add a folder here as a project
(below), and with **Terminal** ticked it can open a terminal here in one of this machine's projects (below). It can't
change accounts or existing bindings. Turning sharing off closes every connection, and every terminal it opened.

### Add a project on another machine

With another machine connected, **Add project** first asks where: this machine (the usual page) or one of your
machines. On another machine, type a path there (`~/code/app`): its folders are listed as you type, and Tab completes.
Only its home, its projects' folders and its bound folders can be reached from another device, never a hidden folder
in them (a project or bound folder that is itself hidden is the exception), SkyeLab's own settings and data, an account's config folder, or app data such as `~/Library`; for a folder elsewhere (another volume), bind it or add a project there on that machine first. **Add** then asks which of *that* machine's accounts the folder runs on; there
is no "leave unbound" and no default. That machine binds the folder in its own `accounts.toml`, exactly as its own
Add project would, and the project shows in your sidebar with its **On <machine>** badge at once, with a new thread
open in it. A folder already bound there
keeps its account. Without the scopes ticked on that machine, the page says which one to turn on there.

### A terminal on another machine

On another machine's thread (or its new-thread page), **⌘J** opens a terminal whose shell runs **on that machine**, in
the thread's folder there (its worktree) or its project's, under the account that folder is bound to there. It opens
in the usual bottom panel with the usual tabs, splits and keys; its tab says **On <machine>** instead of an account.
**Run script: …** in the palette runs that project's scripts there the same way. That machine needs **Terminal**
ticked for this device in its Settings → Sharing & access; otherwise the pane says which scope to turn on there.
Ticking **Terminal** lets that device run any command on the machine as you. Revoking the device, or turning
Terminal off, ends the shells it opened at once, but not processes deliberately detached from them (`nohup`, `setsid`). A
device has at most 8 terminals open on a machine. When the connection drops, that machine ends the terminals and the
pane says so; open a new one once it is back. A Windows machine can't serve terminals yet: the pane says so.

## Your machines

Every machine you add is part of this window: it connects when SkyeLab starts, reconnects by itself after a drop
(waiting a little longer after each failed try), and its projects and threads show next to this machine's. You don't
switch to a machine, and nothing about a project tells you where it lives except a small **On <machine>** badge.

**Settings → Machines** (under Connections) manages them: whether this machine is shared (its **Sharing &
access…** button goes to the switch and who may connect), and under **Your machines** every machine you added, with
its state, an on/off switch, **Retry** (while it is on and not connected: a fresh connection, its wait starting over; that machine's open thread pages stay and pick up where they were),
**Trust it** (when the name now answers from another machine, below) and **Forget** (removes it and turns off delegating to it; adding it again still
checks it is the same machine). Your online tailnet devices not added yet are listed there too, with **Add**. **Add by
MagicDNS name**: type a name such as `desktop.example.ts.net` and click **Connect**. Only full MagicDNS names work,
not IP addresses or short names. The other machine must have sharing turned on. The first time, it must also allow
this device: Settings → Machines → **Waiting for approval** shows this device's code; check that the other machine
shows the same code, click **Allow** there, and this window connects within a few seconds. On a Mac, the first
connection after an update may ask for your keychain password: SkyeLab reads this device's key from the keychain
then, and only then (never at startup, and never just to share this machine). If you deny it, that connection stops
and says so, and SkyeLab asks again the next time it connects. Machines you switched to in older versions of SkyeLab
are added (on) the first time this version starts.

The machine chip at the start of the strip under the composer (**Studio Mac ⌃⌄**, your machine's name) opens a menu
of this machine, your machines with their state, and online devices not added yet (picking one adds it). Its last
row, **Manage machines…**, opens Settings → Machines, as does picking one of your machines. The status bar's
**Machines** item (**1 machine**, **1 of 2 machines** while one is still connecting, **Machines off**) says how
many are connected; hover it for each one's state, click it for Settings → Machines.

- **One list.** A machine's threads join the sidebar under **Pinned**, **Working** and the days, mixed in by when
  they last changed, each row with its project, the agent's last reply, its status and its account. Each row's bottom
  line names the machine after a screen icon (`desktop` for `desktop.example.ts.net`), and its hover card says
  **Runs on** the full name. A thread started, renamed, settled or finished there shows here at once (a machine on an
  older SkyeLab, without the live list, is listed again a second after it changes instead).
- **Projects and the filter.** The sidebar's project filter lists every machine's projects, another machine's as
  **app · On desktop**, so you can narrow the list to them. The thread filter (search) covers other machines' rows
  too, matching their titles and last replies (this machine's threads also match older messages).
- **New thread** works the same for a project on another machine: with the list narrowed to it (or when it is your
  only project), **New thread** and its shortcut open a new thread page aimed at that machine; otherwise the **New
  thread in…** picker lists it as **New thread in: app · On desktop**. Your first message starts the thread there,
  under the account that machine has bound to the folder (this machine never picks one for it).
- When a project of the same name is on more than one connected machine, the machine chip under a new thread's
  composer is a menu (**Run on**): pick where the thread runs before you send, and what you typed comes along. After
  the first message the chip is a plain label: a thread stays on its machine.
- Click a row to open the thread right here, as the page. It is the same thread page as this machine's, with an
  **On desktop** pill in its header: the same timeline, approval cards, questions and plans, and the same composer.
  The model, effort and permission menus list what that machine has for the folder's provider (Full access is left
  out: turn it on at that machine), each send carries your picks, and you can attach images and text files (up to
  4 MB in all per message). Its agent runs on that machine, on that machine's accounts; nothing here can change its
  accounts, bindings or projects. A machine running an older SkyeLab takes plain messages only: a send with a pick or
  a file says to update SkyeLab there.
- Settle and snooze its threads from the row's hover buttons and right-click menu, with **Undo**: the thread is
  settled or snoozed on that machine, so its own sidebar shows it there as well, and the row moves to this list's
  **Settled** or **Snoozed** shelf, after this machine's own shelved threads. While the machine is offline, the
  buttons say so and change nothing. A machine on an older SkyeLab answers with a note to update SkyeLab there.
- A thread that finishes while you look elsewhere reads **Done** until you open it. That mark is kept while SkyeLab
  runs, not saved. A machine on an older SkyeLab shows no pins or reply previews and can't take question answers.
- A machine that isn't connected shows one short row under **Machines** in the sidebar, such as
  `desktop · Waiting for approval` or `desktop · Reconnecting`, with its last rows still listed while it is being
  reached. Hover it for the full reason; click it for Settings → Machines.
- Turning a machine off (or Forget) closes its threads' pages and drops its rows. The command palette lists
  **Connect to <machine>** for each machine with a checkbox, and each connected machine's threads as **Open thread:
  <title> · <machine>**.
- **Changes, files and git there.** With **Browse folders** ticked for this device on that machine (beside **Run
  threads**), a thread there shows that machine's branch and changed-file count under its composer (read again every
  15 seconds and after a reconnect), and **Open
  Changes** shows its diff as that machine has it, read again every few seconds. **Commit**, **Push**, **Pull** and
  **Open PR** run there, under the account that machine has bound to the folder and its GitHub login: nothing of
  yours is sent. The repo's own git hooks (pre-commit, pre-push) run there, as with that machine's own buttons. The **Files** tab lists that thread's folder and opens files read-only (no hidden files, nothing
  outside the folder), with the same change marks as a local tree. Typing **@** in the composer lists that machine's
  files and models. The branch chip under the composer lists that machine's branches and switches or creates one
  there (the thread details card stays this machine's); that machine refuses while an agent works in that folder or
  while it has uncommitted changes you can see (commit or stash them there first; a hidden untracked file doesn't
  count; a worktree thread's branch is its own). **Run script: …** in the palette runs that machine's
  project scripts there. A new thread there can pick **New worktree** in the composer's checkout menu, and its branch chip then
  picks the branch the worktree starts from (**From <branch>**). The status bar names that thread's folder and machine.
  The Changes tab follows the thread you show there, and **Pull request** in Open a surface opens its PR. Quitting with
  another machine's thread shown reopens it at the next launch, once that machine is back. A machine on SkyeLab from
  before Changes and Files came shows none of this; one that has them but not the newest still shows Changes, Files,
  the branch and count, Commit, Push, Pull, Open PR and the checkout menu, without the `@` files, the Files marks and
  branch switching.
- Terminals, worktree discards and GitHub pages are this machine's only for now. Usage (Usage dialog) and
  Settings → Accounts also list every connected machine's accounts, read-only. A screenshot the
  other machine's store didn't keep reads **Image (205 KB) not kept**, on the desktop and in the mobile app.

### Forwarding a port from the other machine

When an agent on the other machine starts a dev server (say on port 5173), you can open it here. Press ⌘K (Ctrl+K)
while one of that machine's threads is the page (or while it is the only machine you added) and type the port number. **Forward Port 5173 from <machine>** forwards it. A note then
says which address it got on this machine: `127.0.0.1:5173` when nothing here uses that port, or another free port.
For each forwarded port, the palette then lists **Open Forwarded Port** (a browser tab at its address),
**Copy Forwarded Address** and **Stop Forwarding**. Type "forward" to find them.

- Only ports on the other machine's own loopback (127.0.0.1 or ::1) can be forwarded, and only from 1024 up. It
  refuses SkyeLab's own port, and the well-known ports of services that would hand over the machine or its data
  without a login (Docker's API, Kubernetes, Screen Sharing/VNC, Remote Desktop, adb, php-fpm, Jupyter, WebDriver,
  Consul, Java, Python and Go debuggers, ngrok's API, databases such as MySQL, Postgres, Redis, MongoDB and Elasticsearch, a SOCKS proxy, browser and Node
  debuggers; the full list is in [remote-port-forwarding.md](remote-port-forwarding.md)). Dev-server ports such as
  3000, 5173 or 8080 forward fine. A port with nothing listening is refused with a note.
- The local end listens on 127.0.0.1 only, so other devices on your network can't use it. Any program on this
  machine can, as with any local port, and so can web pages open in your browser here (as with a dev server you
  run yourself).
- Forwards stop when you stop them, turn the machine off, or the connection drops. After a reconnect, forward again.
- A forwarded page opens in a private tab: its cookies and storage aren't shared with your other tabs or other
  forwards, and are gone when the tab closes. It stays private after the forward ends: Duplicate tab opens another
  private tab, Reopen Closed doesn't bring it back, and Open in system browser is off. A copied address pasted into
  another browser gets no such separation.
- The other machine must run a SkyeLab that knows forwarding (protocol 1.5). For an older one, the palette says
  it runs an older SkyeLab.

T3 Code can also show a thread on a machine reached only through another machine's link (read-only, "via"). SkyeLab
machines don't link to each other yet, so every machine you add is one this app connects to directly.

Before connecting, SkyeLab asks this machine's own Tailscale who is at the address it dialled. It connects only to
one of your own devices (same Tailscale user, not tagged), and it remembers that machine's Tailscale node for the
name. If the name later answers from another node, its threads close and Settings → Machines offers **Trust it**: trust it only if
you replaced or renamed that machine. If your Tailscale says the machine isn't yours or can't answer, the status says
so and nothing is sent to it. If the machine claims to be a different node than your Tailscale sees, the status says
so and nothing is listed or sent after the handshake. After a reconnect nothing is asked of the machine until it is
checked again, and a refusal clears its projects and threads from the window.

On the phone, the first screen after connecting is the same flat thread list, and a thread shows the same timeline in
compact rows: tap a "Worked for …" line, a shell command or a subagent card to open it. Questions, plans and
permission requests wait above the message box with buttons big enough for a thumb.

The mobile app remembers the machine for the name too, with the same **Trust it** warning ("This isn't the machine
you connected to before"). It can't ask a local Tailscale, so it goes by the node id the machine reports about itself:
that catches a reused name or a replaced machine, but not a machine that lies about its id.

## Other machines' accounts and usage

While a machine is connected, **Usage** lists its accounts under your own as **On <machine>**: each one's limit bars,
**Limited** and **Not signed in**, as that machine last read them, and what each one's turns there cost in the range
you picked (Today, 7 or 30 days; or their tokens). The total and the daily chart above add every connected machine's
spend (muted on each day's bar) and how many machines spent in range; their tokens show as **Other
machines**. Pick one account to see only
its own. **Settings → Accounts**
shows the same machines read-only, with the agent CLIs installed there; change them in SkyeLab on that machine. The
other machine must run a SkyeLab that speaks protocol 1.9 or newer; an older one is simply not listed.

## Letting agents delegate to another machine

An agent can start and drive threads on another of your machines, under that machine's own account for each folder.
Both machines must agree:

1. On this machine, link the other one (its threads show in your list), then turn on **Let my agents delegate here**
   for it in Settings → Machines → Delegation.
2. The first time an agent tries, the other machine lists the request in Settings → Sharing & access → **Delegation
   requests**, naming this machine, the agent's account and its Claude login. Click **Allow** there. It is offered only
   when an account on that machine is signed in to the same Claude login (email and organization). **Revoke** under
   **Allowed delegation** takes it back.

The child's header there says "Delegated by <your thread> on <this machine>", and your thread lists it under Subagents
with "on <that machine>". Details and limits: [remote-delegation.md](remote-delegation.md).
