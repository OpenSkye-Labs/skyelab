# One thread view (protocol 1.10)

A thread on another machine opens in the same `ThreadView` as a local one (`workspace/thread_remote.rs`), so its
header, timeline, approval cards, questions, plans and composer are this machine's. T3 does the same: one chat view,
fed per machine.

## How the view is fed (an adapter, not `skyelab_env::Source`)

`ThreadView` is built around a local store row, a local agent session, git in its folder and a folder watch.
Routing it through `Source` would mean rewriting that core, so a remote thread is a `ThreadView` in remote mode
(`ThreadView::remote`, a `RemoteLink`):

- Records come from the machine's event stream (`EnvEvent::Thread`, the client's watch with gap filling) into the
  same `push` a local agent's records go through. A prompt marks a turn running, its result ends it.
- Send, Interrupt (and Stop), permission answers, plan approvals and question answers go to the machine's daemon.
- `thread` (the local store row) and `session` stay `None`, so no store write, launch, kill, git read or folder
  watch ever uses a remote id or a remote path. The view lives in its machine's tab list (`env.tabs`), never in
  `open_threads`, so this machine's remote-call routing, details card, terminals and scripts never see it, and its
  events (Changes, scripts, side chats) go nowhere. `@` file and thread menus, side chats, forks, project rules and
  answer attachments (paths here) are off for it.
- Retry and reconnects rebind the view to the new connection (`rebind_remote`); its watch resumes after the last seq
  shown. Turning the machine off, Forget, or an untrusted node still closes its pages.

## What the composer offers

The folder's provider comes from `Project::provider` (1.10, the provider of the account the folder is bound to
there), else from the thread's account in the machine's resources. The model and effort menus list that provider's
models from the machine's 1.9 resources (`Machines::all()`), the permission menu its modes without Full access. The
footer shows the machine and the thread's account as that machine names it (ids are opaque). A new thread's machine
chip is a menu when a project of the same name is on more than one connected machine (`env_draft_machine.rs`);
picking moves the draft there with its text. Once the first message is sent the chip is a label.

## The wire (1.10)

`start_thread` and `send_message` take an optional `options`: `model`, `effort`, `mode` and `attachments`
(`{name, data}`, standard base64). A send with nothing picked, the mode as the thread runs there and no files carries
no `options`, so a 1.9 machine still takes it. The client never sends `options` to a machine older than 1.10: the
call fails at once with "update SkyeLab on <machine>" (`Client::start_thread_with`). The daemon's message cap is
8 MiB to carry attachments, but only for an approved connection: until its hello is approved a connection reads
messages of at most 64 KiB (`serve::widen` re-wraps the socket with the full cap; tokio-tungstenite can't change a
live stream's config), so a client must wait for the hello reply before it sends anything else: bytes sent
before it are dropped. A message carries at most 10 files and 4 MiB decoded (`TurnOptions::decoded`, checked before
decoding), names cut to their last path component. A prompt over the 120,000-character limit is refused with that reason before
anything else, and another machine's message is refused while 16 messages already wait behind a running turn
(a Cursor turn queues every follow-up).

## What the serving machine checks

Every value is checked against what that machine offers for the folder's provider, the same lists its resources
advertise (`workspace/remote_turn_options.rs`): an unknown model, effort or mode is refused whole before anything
runs, and so is `bypass` (Full access is turned on at that machine only). `accept_edits` (Accept edits) stays allowed: it is a
mode this machine offers locally too, and an approved device can already allow each edit from its approval cards. Each file goes through the agent's own
attachment checks (`Attachment::new`: size and kind by content; images, PDFs and text) and the provider's fit
(`composer_fit::unfit`). The pick and mode then go on the thread as a pick there would, and the files ride with that
one message only. The account is never the client's: the folder's binding there decides it, as for every remote call.
A backend that can't honour options refuses them (`Backend::start_thread_with`'s default), never drops them.

## Not yet

The composer's `$`, `/` and `#` menus on a remote thread (they would list this machine's skills, commands and
threads). Its `@` menu lists that machine's files and models (1.14), and Cursor's and Antigravity's models come from
that machine's last listing ([remote-resources.md](remote-resources.md)). The worktree choice of a remote new thread,
its branch, Changes and Files came with 1.12: [remote-changes.md](remote-changes.md).

## Sent chips (1.15)

A prompt or steer event can carry `sent`: the chips and file names the sending app kept with it (#326, its
`sent_messages` JSON, passed through), so a message of files alone still names them. `thread_events_since` fills it
from the store; a pushed row goes out as it is stored, before them, so the view fetches that one event again a second
later (`thread_remote_sent.rs`), once, never polling. The client marks the events it got as pushes
(`ThreadEvent::pushed`, never on the wire), so a replayed row is never fetched again, whatever either clock says. A
fetch the connection dropped is made again when the machine is connected again. File bytes stay on their machine: no previews or thumbnails. An
older machine sends none and ignores the field.
