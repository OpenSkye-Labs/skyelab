//! #286: phones and tablets are Tailscale clients that never share SkyeLab, so the machine list never offers them.
//! The OS is `tailscale status --json`'s `OS` field (Hostinfo.OS): "iOS" for iPhone and iPad, "android", "tvOS".

use skyelab_tailnet::{own_online_peers, parse_status};

#[test]
fn phones_and_tablets_are_not_offered_as_machines() {
    let peer = |id: &str, os: &str| {
        format!(
            r#""{id}":{{"ID":"{id}","DNSName":"{id}.example.ts.net.","UserID":1,"Online":true,"OS":"{os}","TailscaleIPs":["100.64.0.9"]}}"#
        )
    };
    let peers = [
        peer("mac", "macOS"),
        peer("linux", "linux"),
        peer("windows", "windows"),
        peer("iphone", "iOS"),
        peer("android", "android"),
        peer("tv", "tvOS"),
    ]
    .join(",");
    let json = format!(
        r#"{{"BackendState":"Running","Self":{{"ID":"self","DNSName":"me.example.ts.net.","UserID":1,"OS":"macOS"}},"Peer":{{{peers}}}}}"#
    );
    let status = parse_status(json.as_bytes()).expect("parse");
    let mut offered: Vec<String> = own_online_peers(&status.self_node, status.peers)
        .into_iter()
        .map(|p| p.stable_id)
        .collect();
    offered.sort();
    assert_eq!(offered, ["linux", "mac", "windows"]);
}
