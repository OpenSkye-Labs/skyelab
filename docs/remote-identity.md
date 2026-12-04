# A machine's name and its node

Part of [remote.md](remote.md).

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
