//! The names a person may type for another machine.

/// True for a MagicDNS name, `<machine>.<tailnet>.ts.net` (any case, no trailing dot): the only names a person may
/// type for another machine. `tailscale cert` issues certificates only for these, and the client checks the
/// certificate against the exact name, so an IP, `localhost` or a short name could never connect anyway.
pub fn is_magicdns_name(name: &str) -> bool {
    let label = |l: &str| {
        (1..=63).contains(&l.len())
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    let labels: Vec<&str> = name.split('.').collect();
    matches!(labels.as_slice(), [machine, tailnet, ts, net]
        if label(machine) && label(tailnet) && ts.eq_ignore_ascii_case("ts") && net.eq_ignore_ascii_case("net"))
}
