//! The approval's accessibility label says the whole command a screen reader user approves, never a prefix that
//! hides its tail.

#[gpui::test]
fn a_long_commands_label_keeps_its_tail(cx: &mut gpui::TestAppContext) {
    use super::claude_folded_turns_test::one_view;
    use super::thread_model::{ApprovalItem, Item, Items, Record, apply};
    use crate::ui::test_support::snapshots;
    use serde_json::json;
    let command = format!("echo {}; rm -rf ~/TAIL-MARKER", "word ".repeat(60));
    assert!(command.chars().count() > 200);
    let raw = json!({"command": command, "description": "Run it"});
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("go".into()));
    items.push(Item::Approval(ApprovalItem {
        id: "1".into(),
        tool: "Bash".into(),
        summary: skyelab_agent::summary(&raw),
        input: raw.to_string(),
        raw,
        decision: None,
        rule: None,
    }));
    one.view.update(cx, |v, cx| {
        v.items = items;
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    let labels: Vec<String> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(gpui::Role::Label))
        .filter_map(|s| s.label().map(str::to_owned))
        .filter(|l| l.starts_with("Bash"))
        .collect();
    assert!(!labels.is_empty(), "no approval label drawn");
    assert!(
        labels.iter().any(|l| l.contains("TAIL-MARKER")),
        "HIDDEN TAIL: the approval label drops the end of the command: {labels:?}"
    );
}
