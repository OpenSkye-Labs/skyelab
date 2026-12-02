//! Review proofs (#105): the approval diff's "not shown" note follows a resize, and View all opens this ask's change.

use super::thread::ThreadView;
use super::thread_model::{ApprovalItem, Item};
use super::worktree_thread_test::{fixture, open_thread_with};
use crate::ui::test_support::snapshots;
use gpui::{Entity, Modifiers, VisualTestContext};
use serde_json::{Value, json};

fn ask(id: &str, tool: &str, raw: Value, decided: bool) -> Item {
    Item::Approval(ApprovalItem {
        id: id.into(),
        tool: tool.into(),
        summary: raw["file_path"].as_str().unwrap_or_default().to_owned(),
        input: raw.to_string(),
        raw,
        decision: decided.then_some(skyelab_agent::Decision::AllowOnce),
        rule: None,
    })
}

fn seed(thread: &Entity<ThreadView>, items: Vec<Item>, cx: &mut VisualTestContext) {
    let n = items.len();
    thread.update(cx, |v, cx| {
        v.items = crate::workspace::thread_model::Items::from(items);
        v.lists.reset(n, cx);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

fn not_shown(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| snapshots(window))
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .filter(|l| l.contains("not shown"))
        .collect()
}

#[gpui::test]
fn a_diff_cut_by_a_resize_says_so(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx);
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(900.)));
    cx.run_until_parked();
    let long = format!("let a = [{}];", "11, ".repeat(75));
    let raw = json!({"file_path": "/tmp/skyelab-test/src/lib.rs", "old_string": "let a = 1;", "new_string": long});
    seed(&thread, vec![ask("perm-1", "Edit", raw, false)], cx);
    assert!(not_shown(cx).is_empty(), "PRECONDITION: the diff fits the wide window");
    cx.simulate_resize(gpui::size(gpui::px(420.), gpui::px(900.)));
    cx.run_until_parked();
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    let b = cx
        .debug_bounds("approval-diff")
        .expect("PRECONDITION: the diff is drawn");
    assert!(
        b.size.height >= gpui::px(159.),
        "PRECONDITION: the narrow box is capped: {b:?}"
    );
    assert_eq!(
        not_shown(cx).len(),
        1,
        "HIDDEN_AFTER_RESIZE: rows cut by the resize, no note"
    );
}

#[gpui::test]
fn view_all_opens_this_asks_change_under_a_reused_id(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx);
    let old = json!({"file_path": "/tmp/skyelab-test/src/lib.rs", "old_string": "let a = 1;", "new_string": "let a = 2;"});
    let content = (1..=12)
        .map(|i| format!("let w_{i} = {i};"))
        .collect::<Vec<_>>()
        .join("\n");
    let new = json!({"file_path": "/tmp/skyelab-test/src/new.rs", "content": content});
    seed(
        &thread,
        vec![ask("perm-1", "Edit", old, true), ask("perm-1", "Write", new, false)],
        cx,
    );
    let all = cx
        .debug_bounds("approval-view-all")
        .expect("PRECONDITION: the Write offers View all");
    cx.simulate_click(all.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("approval-view-all-dialog").is_some(),
        "PRECONDITION: a dialog opened"
    );
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("diff-viewer-code-11").is_some(),
        "VIEW_ALL_OTHER_ASK: View all opened the older ask's change, not the Write being asked"
    );
}
