//! Waiting-for-approval rows name the device their Allow / Deny acts on.

use super::calls::sharing_workspace;
use super::*;
use crate::ui::test_support::snapshots;
use std::collections::BTreeMap;

fn req(node: &str, device: &str, key: &str, code: &str) -> skyelab_daemon::AccessRequest {
    skyelab_daemon::AccessRequest {
        node_id: node.into(),
        device: device.into(),
        user: "me@example.com".into(),
        key_hash: key.into(),
        code: code.into(),
    }
}

#[gpui::test]
fn two_waiting_requests_have_distinct_allow_and_deny(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    cx.dispatch_action(crate::workspace::OpenSettingsSection {
        section: crate::settings::Section::Sharing,
    });
    cx.run_until_parked();
    // The same device asking twice with a new key (it may keep two requests) as well as another device.
    f.remote.update(cx, |r, cx| {
        r.requests = vec![
            req("nTab", "tablet.example.ts.net", "k1", "1111"),
            req("nTab", "tablet.example.ts.net", "k2", "2222"),
            req("nLap", "laptop.example.ts.net", "k3", "3333"),
        ];
        cx.notify();
    });
    cx.run_until_parked();
    let mut seen: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut names = Vec::new();
    for s in cx.update(|window, _| snapshots(window)) {
        if let (Some(role), Some(label)) = (s.role(), s.label())
            && role != gpui::accesskit::Role::Label
            && !s.hidden()
        {
            names.push(label.to_owned());
            *seen
                .entry((format!("{role:?}"), label.to_owned()))
                .or_default() += 1;
        }
    }
    assert!(
        names.iter().any(|n| n.starts_with("Allow")),
        "no Allow drawn: {names:?}"
    );
    let dup: Vec<_> = seen.into_iter().filter(|(_, n)| *n > 1).collect();
    assert!(
        dup.is_empty(),
        "controls sharing a name on Sharing & access: {dup:?}"
    );
}
