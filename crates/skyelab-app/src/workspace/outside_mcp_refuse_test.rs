//! Criterion 8: a bridge with no client, no app, an id SkyeLab never made, or a missing token file gets a clear
//! error on every call, and a made-up id raises no prompt and changes no settings.
#![cfg(unix)]

use super::outside_harness::{Outside, open};
use gpui::TestAppContext;
use serde_json::json;

#[gpui::test]
fn unknown_or_missing_clients_get_clear_errors_and_no_prompt(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let before = std::fs::read_to_string(&o.settings).unwrap_or_default();

    let mut none = o.bridge(None);
    let (err, text) = none.call_in(cx, "list_projects", json!({}));
    assert!(
        err && text.contains("--client") && text.contains("Connected apps"),
        "{text}"
    );

    let made_up = "skyc_0123456789abcdef";
    let mut unknown = o.bridge(Some(made_up));
    let (err, text) = unknown.call_in(cx, "list_projects", json!({}));
    assert!(err && text.contains("Connected apps"), "{text}");
    assert!(o.prompt(cx).is_none(), "a made-up id raised a prompt");
    assert_eq!(
        std::fs::read_to_string(&o.settings).unwrap_or_default(),
        before,
        "settings changed"
    );

    // A real client whose token file is gone.
    let id = o.connect_app("Claude Code", "work", cx);
    std::fs::remove_file(o.data.join("outside").join(format!("{id}.token"))).expect("rm");
    let mut lost = o.bridge(Some(&id));
    let (err, text) = lost.call_in(cx, "list_projects", json!({}));
    assert!(
        err && text.contains("token") && text.contains("Connected apps"),
        "{text}"
    );

    // No SkyeLab running: an empty runs root.
    let other = o.connect_app("Codex", "work", cx);
    let empty = o.rig._home.path().join("no-app");
    let mut alone = Outside::bridge_at(&empty.join("run"), &o.data, &other);
    let (err, text) = alone.call_in(cx, "list_projects", json!({}));
    assert!(err && text.contains("isn't running"), "{text}");
}
