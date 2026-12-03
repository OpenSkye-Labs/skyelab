# Machine resources (protocol 1.9)

`subscribe_resources` answers with this machine's `MachineResources` and pushes the
whole set again (`ServerMessage::Resources`) each time it changes: each agent CLI's `--version` (or not installed), its
models, efforts and permission modes (Claude's fixed list; Codex's once listed this session; Cursor and Antigravity
none yet), and every account in accounts.toml as id, label, provider, signed in yes/no/unknown, its newest limit
windows, and Limited with its reset. Never a path, an email or a token: a label holding an `@` (an email used as the account's name) goes out as the account id instead. The app rebuilds the set every 15 s while a
connection subscribes (`machine_resources.rs`), and the daemon pushes only a set that differs (`Resources`, a watch).
Each `RemoteEnv` subscribes when its connection is approved and keeps its machine's set in the app's `Machines` book
(`environment_resources.rs`) until it disconnects; Usage and Settings → Accounts read it there. The client cuts each
list to 64 entries and each string to 120 characters without control or bidi characters
(`MachineResources::bounded`), and never asks a machine older than 1.9.
