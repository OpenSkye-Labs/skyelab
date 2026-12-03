# Remote environments

Part of [architecture.md](architecture.md).

The app can serve this machine to your other devices. It is **off by default**: Settings → Sharing & access's "Share this machine
on my tailnet" switch (`skyelab::ToggleSharing`) turns it on, and the choice is saved as `share_on_tailnet` in
`settings.toml`, next to `accounts.toml` (never in it). The status bar item (it opens Settings → Sharing & access) says
`Sharing`, `Starting…`, `Not sharing` or `Sharing failed`; its tooltip and accessible name carry the rest
(`Sharing on <MagicDNS name>:7287 · certificate valid until <date>`, or the exact reason it couldn't start: Tailscale
not installed, not running, logged out, no certificate). Turning it off stops the listener and closes every connection, even when the choice can't be
saved (the error shows). Closing the last window stops it too, except on macOS and in Keep running in background, where it goes on. A remote call still queued when sharing went off, or one
whose client gave up waiting (30 s), never runs.

**Tailnet setting needed: HTTPS certificates.** Every connection is `wss://` with this node's Let's Encrypt
certificate for its MagicDNS name (`machine.tailnet.ts.net`), from `tailscale cert`. In the Tailscale admin console,
open **DNS** (https://login.tailscale.com/admin/dns) and turn on **MagicDNS** and **HTTPS Certificates**. Without
them sharing refuses to start and says which one is off; there is no plaintext fallback. Turning HTTPS certificates
on publishes each machine's name in the public Certificate Transparency logs (not its address or anything on it).

The certificate and key live in `<data dir>/skyelab/tls/` (mode 0700; `~/Library/Application Support` on macOS).
They are fetched when sharing starts and checked again daily; `tailscale cert --min-validity 336h` renews any
certificate with less than 14 days left, and the new one is served at once, without dropping connections. A failed
renewal keeps the current certificate and retries hourly. A fetched certificate is used only if it names this node
exactly, is valid now, and matches its key.

**Trust model.** Every TCP connection goes through the daemon's gate, in order, before a single byte is read:

1. The listener binds to this node's tailnet IPs only, never a wildcard. If Tailscale reports no IP, sharing fails.
2. `tailscale whois` on the socket's peer address must name one of **your own, untagged** devices: the node's user
   and the profile's user both equal this node's user, the node has no tags, and it isn't this node itself (another
   OS user on this machine could reach the tailnet IP too). Tagged nodes belong to the tailnet, not to you, so they
   are refused even if you tagged them. A whois error or timeout refuses the connection. At most 16 connections wait
   on whois at once, and at most 4 from one address, so one tailnet member can't take every slot from your devices.
   An address whois just refused as someone else's is dropped without another whois for 30 s.
3. TLS 1.3 with this node's certificate. A client speaking plaintext fails here.
4. A WebSocket handshake carrying an `Origin` header is refused: that is a web page open on one of your devices,
   which would pass whois.
5. The first message must be a compatible `hello` carrying a **device key the user approved for that node**
   (below). Nothing but hello is answered before that.

**Device approval.** Whois proves "one of my machines", not "the SkyeLab app I opened": any process running as the
user on any of their tailnet machines passes it, an agent with network access included. So each client install has
a device key (32 random bytes, `skyelab_protocol::new_device_key`) that it sends in hello (protocol 1.2), and the
sharing machine admits a hello only if `(whois node StableID, SHA-256 of the key)` is in `approved_devices` in its
`settings.toml`. The daemon enforces it (`Daemon::set_approved`, `Config.approved` from the first connection);
the app only edits the list.

- An unknown pair is refused `not_approved` and listed as a request: at most 16, two per node (the newest
  replaces the oldest, so one machine making keys can't push other devices off the list), each dropped 10 minutes
  after its last try. Settings → Sharing & access and the status bar show "<device> (<user>) wants to connect" with a code: the
  first 16 hex chars (64 bits) of the key's hash, too many to grind a look-alike key for a code seen on screen.
  The client works the code out from its own key and shows it too, so the user can tell their app's request from
  another program's. Allow saves the pair, then admits it. Deny drops the request and answers `denied` until
  sharing restarts (in memory only: "not now"). A connection is listed under connected devices only once its
  hello was approved.
- Revoke applies first, then saves (an off switch works even when saving fails): `set_approved` closes every open
  connection whose pair is gone. The hello check and the record of which pair a connection used happen under one
  lock that `set_approved` also takes, so a revoke can't miss a hello passing at that moment. A revoke, a Disconnect
  or the connection closing also cancels its `CallGate`: a call already read but not yet dispatched is refused, and an agent
  call still waiting for the UI (`UiAgents`) is abandoned, so it never runs. A read the store is already serving
  still finishes. A connection blocked writing to a client that stopped
  reading closes when that write times out.
- The client maps the codes to `DisconnectKind::NotApproved` / `Denied` (additive kinds; match with `_`) and, while
  not approved, retries at least every 3 s, so an Allow takes effect within seconds. Desktop shows "Waiting for
  approval … (code …)" or "That machine denied this device"; mobile shows the client's message. A linked machine
  still waiting shows this device's code in its sidebar row's hover card and under Settings → Machines → Waiting for
  approval (the row opens that page).
- A `settings.toml` that can't be read approves nobody. A client older than 1.2 sends no key, so it is always
  refused `not_approved` (and never listed: there is nothing to approve).

**Where the key lives, and what that stops.** The key is what separates SkyeLab from another program of the same
user on an approved machine, so it lives outside every project folder and, where the OS can, where other programs
can't read it:

- macOS release builds: a keychain item SkyeLab creates (service `dev.openskye.skyelab`). Its default access list
  trusts only the program that made it, so an agent running `security find-generic-password` or reading files gets
  a system prompt, not the key. Debug builds use the file below, so a throwaway `HOME` never touches the login
  keychain.
- **When it is read:** on the first connection to another machine (Connect, a linked machine, a machine opened at
  launch), never at startup: an ad-hoc-signed build looks like a new app to macOS after every update, so the read
  can prompt for the keychain password, and someone who never connects anywhere never sees that. It is read once,
  on the connection's own thread (`skyelab_client::LazyDeviceKey`), and kept for the run. Denying the prompt stops
  that connection with "couldn't read this device's key"; the app keeps working, and the next connection asks
  again. Sharing this machine (the daemon, pairing a phone) never reads it: only clients send a key.
- Windows, Linux: `<config dir>/skyelab/device-key`, mode 0600. That keeps other OS users out, but not another
  program of the same user: an agent on such a machine that reads the file and replays it passes. Their secret
  stores have no per-app access control either, so they wouldn't do better.
- Mobile: a file in the app's sandboxed data dir. Other apps can't read it and the phone runs no agents.

It stops: a script, tool or agent on one of your machines that dials the port without SkyeLab's key, including one
that makes its own key (it gets a prompt with a different code, which you deny); a key replayed from another node.
It doesn't stop:

- on Windows and Linux, a same-user process that reads the key file;
- on macOS, a user who answers "Always Allow" to that prompt, a process that can debug or patch SkyeLab itself,
  or one that plants the keychain item (readable by every app) before SkyeLab's first release run;
- a machine you connect to learns your key (it is sent in hello). A compromised one could replay it, but only
  from your own approved node, since the node is part of the approval. A challenge-response (HMAC of the key over
  a server nonce) would close that;
- agents on the sharing machine itself: they run as you there and can edit `settings.toml`. The approval guards
  the network, not the host.

TLS client certificates would add nothing here: their private key would sit in the same places.

The client (`skyelab-client`) checks the server in turn: it dials only addresses in Tailscale's ranges, speaks only
`wss://`, and accepts only a certificate chain that verifies against the Mozilla roots (`webpki-roots`) whose leaf
names exactly the MagicDNS name it dialled (a wildcard isn't enough). It refuses to dial an IP address, because no
certificate can vouch for one. 100.64.0.0/10 is also carrier-grade NAT space, so the address check alone can't stop
a hostile network (a phone with the VPN off) from pointing the name at another subscriber's 100.x host; the
certificate check does.

**What a connected device can do.** List projects and threads, read thread events, start a thread in an existing
project, send follow-ups, interrupt, and answer a permission request the thread's agent waits on
(`answer_permission`, 1.3: Allow once, Allow for this thread or Deny, exactly as a click in the thread there; on an
ExitPlanMode request an allow approves the plan and moves the thread out of Plan, as Approve does there; the reply waits
until the agent took it), and answer an AskUserQuestion (`answer_questions`, 1.4: one list of labels per question, sent
as a Submit there; the agent refuses a count that doesn't match). Both go through `UiAgents` and its `CallGate` like
every agent call. None needs the thread's tab open here: a follow-up to a thread with no view opens it in the background and resumes
it under its binding (one view per thread, so never a second agent), and follow-ups that can't go in yet queue in order; an interrupt or answer with no agent running is
`NotFound`. It can settle, snooze and restore a thread (`shelve_thread`, 1.6: settled, snoozed until a time, or
neither, never both; the whole state, so an undo is one call), which also goes through `UiAgents` and its `CallGate`:
the window applies it with the same store write and row change as its own sidebar, then answers, so this machine's
store stays the source of truth. A thread not listed here (or archived) is `NotFound`. `Thread.settled_at` and
`Thread.snoozed_until` (1.6) carry the state to clients. A client never sends `shelve_thread` to a machine older than
1.6: `Client::shelve_thread` fails it locally with "update SkyeLab on <machine>". While the machine is offline the
window refuses the action with a note instead of queueing it: a queued shelf would land later on a thread that may have
moved on, and the owning store must decide. An agent on it may delegate here (`delegate`, 1.8) once this machine links its account: [remote-delegation.md](remote-delegation.md). It can forward ports from this machine's loopback (below). It can't change a thread's permission mode, add projects,
change accounts or bindings, open terminals or run anything else. Remote calls run through the same `ThreadView` code a local prompt uses, so the account rules are
identical: an unbound folder is refused with an error sent to the client (no fallback account, no thread row), and
the account is recorded on the thread row. A remote-started thread appears in the local window's sidebar with an
unread dot (it never takes the page or focus), and closing it stops its agent, as for any thread. Every stored event, local or remote, is
pushed to connected clients. A reply to `thread_events_since` holds at most 500 events and 8 MiB (half the
client's 16 MiB message limit), and the client asks again from the last seq until it has caught up. A single event
over 8 MiB keeps its seq but arrives as a short notice to open the thread on its own machine. Settings → Sharing & access lists connected devices (MagicDNS name, login, address) with a
Disconnect button.

**Machine resources (1.9)**: each machine's agent CLIs, models, accounts and usage limits, in [remote-resources.md](remote-resources.md).

**Port forwarding (1.5).** A connected device may forward a port on this machine's loopback to itself; the rules
are in [remote-port-forwarding.md](remote-port-forwarding.md).

**Machines are part of the app (no switching).** Every saved machine (`linked_environments` in `settings.toml`,
except those in `disabled_environments`) gets its own `RemoteEnv` at launch (`workspace/env_linked.rs`), made by
`Workspace::dial` (approve each connection, peer verifier, node pin, Trust it), and reconnects with the client's
backoff. The window never becomes one machine: its projects join the sidebar's project filter with an "On <machine>"
badge (a `remote_scope` of (host, project id) beside the local `scope`), its thread rows (built by
`env_sidebar.rs::remote_row`) mix into the day groups with the machine in their meta line, and search filters them by
title and last reply on the client (shortcut: a server-side search call would also match older messages). New thread
aimed at one of its projects (a one-project scope, or the "New thread in…" picker) opens a `RemoteThreadView` that
starts the thread with `start_thread`; that machine resolves the folder's account from its own accounts.toml. Settings
→ Machines lists the saved machines with an on/off switch (`ToggleLinkedEnvironment`), Retry (`RetryEnvironment`:
drop and dial again, so the node and this device's approval are checked afresh), Trust it and Forget, plus online
devices to add and a MagicDNS name field. Only MagicDNS names can be saved (`skyelab_protocol::is_magicdns_name`,
shared with mobile). Older files' `recent_environments` (machines switched to before) are moved into the saved list on
the first launch. Forget removes a machine and its cached shell (below) and leaves its trusted node in
`environment_nodes`; turning one off drops its connection, pages and cache but keeps it saved.
Each machine's rows come from its daemon through `skyelab-client`, with each thread's pin and last reply (1.4:
`Thread.pinned`, `Thread.preview`, the reply's first 400 chars). **The shell stream (1.7)** keeps them current without
polling, and the last one is cached on disk so a machine's threads show at launch before its connection is up: see
[remote-shell.md](remote-shell.md). Opening a thread watches its events (the client fills gaps and replays after
reconnects) into a remote thread page that draws items with the same renderer as a local thread. Send starts a thread
or sends a follow-up there; Stop interrupts it. The palette's port forwarding acts on the machine whose thread the page
shows, else the only connected one (with several and none shown, none).
The status bar's Machines item and the remote thread header say each machine's connection state (connecting, connected,
reconnecting, version mismatch, "that machine didn't accept this device" when its whois refuses you, or
"not connected" when your own whois refuses it, below). The remote's refusal is the client's typed
`DisconnectKind::Refused`: TCP connected, then the server hung up before sending a byte
(a busy daemon or a failed whois look the same). A certificate problem is a separate kind and keeps reconnecting.
The account shows as "Label · id" from the remote's own accounts.toml (protocol 1.1), or the id from a 1.0 server.
Only MagicDNS names can be typed (`skyelab_protocol::is_magicdns_name`, shared with mobile).

A machine not connected shows one short "Machines" row in the sidebar whose hover card holds the full state, and opens
Settings → Machines. A refused or untrusted connection closes that machine's pages. Its listings rebuild the sidebar
only when a hash of everything its rows draw changed; a "Done" mark is kept in memory for a thread that stopped
working unseen.

**A name that moves.** In a shared tailnet a device name can be reused by another node. So the desktop client checks
the dialled address with its own Tailscale: right after the TCP connect, before TLS, `Options::verify_peer` (backed by
the app's `TailscaleCli`, `skyelab_tailnet::verify_own_peer`) runs `tailscale whois` on the socket's peer address and
requires one of your own, untagged devices, the daemon's `is_own_device` rule from the client's side. Another user, a
tagged node, or a whois error or timeout is `DisconnectKind::NotYourDevice`, and nothing (not even a TLS hello) is
sent. The check runs `tailscale status` and `tailscale whois`, each bounded by the CLI's 5 s limit, inside the 10 s
connect budget; a Tailscale slow enough to use it all shows as a plain reconnect, still refused. Hello also carries
the server's node StableID (1.1); with a verifier it must equal the whois id (`DisconnectKind::IdentityMismatch`
otherwise, checked before the version so another node can't stop the client for good), and the client reports the
whois id as `node_id`. On a mismatch the TLS and hello handshake already happened, but no request follows. The first connect to
a name saves that id as `environment_nodes` in `settings.toml`; a later connect or reconnect that presents another node
closes that machine's threads, lists nothing, sends nothing, and shows a warning with a "Trust it" button, which saves
exactly the node shown (refused if a different one answers by then). A `settings.toml` that can't be read refuses the
connection rather than trust an unchecked node. A client without a verifier gets the hello's id unchecked, which is
only what the server says about itself (a node that took over the name and replays the old id passes it). Known
limit, mobile: there is no Tailscale CLI and the official app's LocalAPI is sandboxed, so mobile passes no verifier
and pins from the hello (`nodes.json`, same Trust it flow; missing id once pinned or unreadable pins refuse; a
never-pinned name with no id connects unpinned). That is
the server's word about itself: a node that took over the name and replays the old StableID passes. Upgrade path:
an embedded libtailscale/tsnet node, or the app's LocalAPI if exposed. See [mobile.md](mobile.md), step 4.

**Nothing before the check, nothing after a refusal.** Both apps set `Options::approve_each_connection`: after
hello the client sends nothing (watch refills and requests wait or fail `NotConnected`, pushes are dropped and
refetched) until `Client::approve(hello)` for that exact hello, on every reconnect. A refusal or identity failure (a certificate failure included)
clears the remote projects and threads (mobile: the empty projects screen). Local-only actions don't apply to a remote
thread page: no local terminal, files or worktree controls. Local and remote stores never mix: a remote row's id only
ever goes back to its own machine's connection.

**Restrict the port in your tailnet policy.** The gate already refuses other users and tagged nodes, but an ACL keeps
them from reaching the port at all. A grant that lets only your own devices reach SkyeLab on each other:

```jsonc
// Tailscale admin console → Access controls
{
  "grants": [
    // Each user's own devices may reach SkyeLab on their other devices, and nothing else may.
    { "src": ["autogroup:member"], "dst": ["autogroup:self"], "ip": ["tcp:7287"] }
  ]
}
```

With the default "allow all" policy any tailnet member can open a TCP connection to the port; they are refused at
whois, but replacing the default with grants like the one above is better.
