//! Criterion 10: the token never shows up in the debug log, the snippet or settings.toml; tool names do.
#![cfg(unix)]

use super::outside_harness::open;
use gpui::TestAppContext;
use serde_json::json;

#[gpui::test]
fn the_token_is_never_logged_or_shown(cx: &mut TestAppContext) {
    skyelab_core::debug::set_enabled(true);
    let (o, cx) = open("fake-claude.sh", cx);
    let id = o.connect_app("Claude Code", "work", cx);
    let token =
        std::fs::read_to_string(o.data.join("outside").join(format!("{id}.token"))).expect("token");
    let token = token.trim();
    assert!(
        token.starts_with("skyc_") && token.len() > 60,
        "a real token"
    );

    let mut bridge = o.bridge(Some(&id));
    let _ = bridge.call_in(cx, "list_projects", json!({})); // waiting
    o.approve(&id, cx);
    let _ = bridge.call_in(cx, "list_projects", json!({}));
    let _ = bridge.call_in(cx, "browser_open", json!({"url": "https://example.com"})); // refused
    o.revoke(&id, cx);
    let _ = bridge.call_in(cx, "list_projects", json!({})); // revoked

    let logged = format!("{:?}", skyelab_core::debug::recent(10_000));
    assert!(
        logged.contains("list_projects"),
        "tool names are logged: {logged}"
    );
    assert!(!logged.contains(token), "the token reached the debug log");
    let settings = std::fs::read_to_string(&o.settings).unwrap_or_default();
    assert!(!settings.contains(token), "the token reached settings.toml");
    for kind in skyelab_core::outside_clients::Kind::ALL {
        let snippet =
            skyelab_core::outside_clients::snippet(kind, "skyelab-work", "/bin/skyelab", &id);
        assert!(
            snippet.contains(&id) && !snippet.contains(token),
            "{snippet}"
        );
    }
}
