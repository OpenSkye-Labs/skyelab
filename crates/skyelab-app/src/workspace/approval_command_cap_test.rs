//! A long command scrolls inside its approval card, so the card (docked on the composer) never pushes its answers or
//! the command's first lines out of the window.

#[gpui::test]
fn a_huge_command_scrolls_inside_its_card(cx: &mut gpui::TestAppContext) {
    use super::claude_folded_turns_test::one_view;
    use super::thread_model::{ApprovalItem, Item, Items, Record, apply};
    use serde_json::json;
    let raw = json!({"command": format!("make deploy{}", "\necho ok".repeat(400)), "description": "Run it"});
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
    let h = cx
        .debug_bounds("approval-command")
        .expect("the card draws its command")
        .size
        .height;
    assert!(h <= gpui::px(400.), "UNCAPPED approval command: {h:?}");
}
