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
  **Run threads** only; tick the others per device. Each says what it allows beside it; **Add projects** needs
  **Browse folders** too, to pick the folder. A change applies to its next request; turning **Run threads** off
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

How your machines show in this window, Settings → Machines, reconnects, other machines' threads and forwarding a port: [user-guide-machines.md](user-guide-machines.md).

## Other machines' accounts and usage

While a machine is connected, **Usage** lists its accounts under your own as **On <machine>**: each one's limit bars,
**Limited** and **Not signed in**, as that machine last read them, and what each one's turns there cost in the range
you picked (Today, 7 or 30 days; or their tokens). The total and the daily chart above add every connected machine's
spend (muted on each day's bar) and how many machines spent in range; their tokens show as **Other
machines**. Pick one account to see only
its own. **Settings → Providers**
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
