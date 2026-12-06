# Machine resources (protocol 1.9)

`subscribe_resources` answers with this machine's `MachineResources` and pushes the
whole set again (`ServerMessage::Resources`) each time it changes: each agent CLI's `--version` (or not installed), its
models, efforts and permission modes (Claude's fixed list; Codex's as last listed this session; for Cursor and
Antigravity, which list models per account, the models every such account offers, none while any account's list is pending or failed. Lists come from a composer here or,
while another machine watches, from one listing per account (Codex: once) through the first folder bound to it,
`machine_models.rs`; a failed or empty listing is asked again on the next refresh), and every account in accounts.toml as id,
label, provider, signed in yes/no/unknown, its newest limit windows, Limited with its reset, its own model list where
the provider lists per account (`models`, 1.14: a remote thread offers its own account's, only "Account default" while that one is pending, never another's; a pick is checked against
the folder's account's list), and (1.14) what its turns
cost per day for the last 30 days (`spend`: days ago, cost in millionths of a dollar, tokens, turns; days with none
left out). The Usage page shows each remote account's spend for the chosen range, and with no single account picked its total
and chart add every connected machine's. Never a path, an email or a token. An account id holding an `@` goes out as `acct-` and 16 hex digits of its HMAC-SHA256, keyed with a random secret kept owner-only in this machine's data dir (`published-ids.key`), so a peer can't test guessed addresses; `skyelab_core::published_id::account_by_published_id` maps it back here. A label holding an `@` goes out as the account id, or as "<Provider> account" when the id is private too. With no secret (the file can't be kept and the system has no randomness), such accounts are left out: never a fixed key. The same rule covers thread rows (`account_id` keyed, or `private` without a secret; a label or history note holding an `@` is left out), so no `@` leaves the machine. The app rebuilds the set every 15 s while a
connection subscribes (`machine_resources.rs`), and the daemon pushes only a set that differs (`Resources`, a watch).
Each `RemoteEnv` subscribes when its connection is approved and keeps its machine's set in the app's `Machines` book
(`environment_resources.rs`) until it disconnects; Usage and Settings → Providers read it there. The client cuts each
list to 64 entries and each string to 120 characters without control or bidi characters
(`MachineResources::bounded`), and never asks a machine older than 1.9.
