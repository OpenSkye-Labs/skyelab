//! Acceptance (#105): an approval never lets the user allow lines they can't see. A file change whose diff is taller
//! than the card's diff box marks the cut with a fade and offers View all, which opens the whole change; one that fits
//! shows whole, with neither.

use super::thread_model::{ApprovalItem, Item};
use super::worktree_thread_test::{fixture, open_thread_with};
use crate::ui::test_support::snapshots;
use super::thread::ThreadView;
use gpui::{Entity, Modifiers, VisualTestContext};
use serde_json::{Value, json};

fn lines(prefix: &str, n: usize) -> String {
    (1..=n)
        .map(|i| format!("let {prefix}_{i} = {i};"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Draws one waiting approval of `tool` with input `raw` as the thread's only row.
fn draw<'a>(
    tool: &str,
    raw: Value,
    cx: &'a mut gpui::TestAppContext,
) -> (super::worktree_thread_test::Fixture, &'a mut VisualTestContext) {
    let (f, _, cx) = draw_in(tool, raw, cx);
    (f, cx)
}

/// [`draw`], also handing back the thread view.
fn draw_in<'a>(
    tool: &str,
    raw: Value,
    cx: &'a mut gpui::TestAppContext,
) -> (
    super::worktree_thread_test::Fixture,
    Entity<ThreadView>,
    &'a mut VisualTestContext,
) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx); // rooted: View all opens a dialog
    let frames = seed(&thread, tool, raw, cx);
    assert!(frames > 0, "the first draw asks for the frame that measures it");
    (f, thread, cx)
}

/// Makes ask `perm-1` of `tool` with input `raw` the thread's only row and draws it with the frame it asks for.
fn seed(thread: &Entity<ThreadView>, tool: &str, raw: Value, cx: &mut VisualTestContext) -> usize {
    let path = raw["file_path"].as_str().unwrap_or_default().to_owned();
    thread.update(cx, |v, cx| {
        v.items = crate::workspace::thread_model::Items::from(vec![Item::Approval(ApprovalItem {
            id: "perm-1".into(),
            tool: tool.into(),
            summary: path,
            input: raw.to_string(),
            raw,
            decision: None,
            rule: None,
        })]);
        v.lists.reset(1, cx);
        cx.notify();
    });
    cx.run_until_parked();
    // The box's overflow is known after its first layout: the frame the card asked for draws it.
    let frames = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    frames
}

/// The accessible names of the card's "N more lines not shown" notes.
fn not_shown(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| snapshots(window))
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .filter(|l| l.contains("not shown"))
        .collect()
}

/// The card says how much it doesn't show, offers View all and a fade, and View all opens the change with row
/// `last` (0-based) in it.
fn offers_view_all(cx: &mut VisualTestContext, last: usize) {
    assert!(cx.debug_bounds("approval-diff").is_some(), "the diff is drawn");
    let said = not_shown(cx);
    let [note] = &said[..] else {
        panic!("HIDDEN_ROWS_UNSAID: one note a screen reader reads too: {said:?}")
    };
    let count: usize = note
        .split(' ')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("the note counts the lines: {note:?}"));
    assert!(
        count > 0 && count <= last && note.ends_with(" not shown"),
        "{note:?}"
    );
    let (note_box, actions) = (
        cx.debug_bounds("approval-not-shown").expect("the note is drawn"),
        cx.debug_bounds("approval-view-all").expect("View all"),
    );
    assert!(
        note_box.bottom() <= actions.bottom(),
        "the note sits with View all, above the answers"
    );
    assert!(
        cx.debug_bounds("approval-diff-fade").is_some(),
        "HIDDEN_ROWS_NO_FADE: rows below the box's cut are marked"
    );
    let all = cx
        .debug_bounds("approval-view-all")
        .expect("HIDDEN_ROWS_NO_VIEW_ALL: rows below the box's cut must be one click away");
    cx.simulate_click(all.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("approval-view-all-dialog").is_some(),
        "View all opens the whole change"
    );
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    let row: &'static str = format!("diff-viewer-code-{last}").leak(); // debug_bounds takes a static selector
    assert!(
        cx.debug_bounds(row).is_some(),
        "the change's last row can be read before it is allowed"
    );
}

#[gpui::test]
fn an_edit_taller_than_its_box_offers_view_all(cx: &mut gpui::TestAppContext) {
    // The issue's case: five lines replaced by six, 11 rows, the box holds about seven.
    let raw = json!({
        "file_path": "/tmp/skyelab-test/src/lib.rs",
        "old_string": lines("old", 5),
        "new_string": lines("new", 6),
    });
    let (_f, cx) = draw("Edit", raw, cx);
    offers_view_all(cx, 10);
}

#[gpui::test]
fn a_multi_edit_taller_than_its_box_offers_view_all(cx: &mut gpui::TestAppContext) {
    let raw = json!({
        "file_path": "/tmp/skyelab-test/src/lib.rs",
        "edits": [
            {"old_string": lines("a", 3), "new_string": lines("b", 3)},
            {"old_string": lines("c", 3), "new_string": lines("d", 3)},
        ],
    });
    let (_f, cx) = draw("MultiEdit", raw, cx);
    let divider = cx
        .debug_bounds("approval-diff-break")
        .expect("a line between the two edits");
    assert!(divider.size.height >= gpui::px(1.) && divider.size.width > gpui::px(100.), "{divider:?}");
    offers_view_all(cx, 11);
}

#[gpui::test]
fn a_write_taller_than_its_box_offers_view_all(cx: &mut gpui::TestAppContext) {
    let raw = json!({"file_path": "/tmp/skyelab-test/src/new.rs", "content": lines("w", 12)});
    let (_f, cx) = draw("Write", raw, cx);
    offers_view_all(cx, 11);
}

#[gpui::test]
fn an_edit_that_fits_shows_whole(cx: &mut gpui::TestAppContext) {
    let raw = json!({
        "file_path": "/tmp/skyelab-test/src/lib.rs",
        "old_string": "let a = 1;",
        "new_string": "let a = 2;",
    });
    let (_f, cx) = draw("Edit", raw, cx);
    assert!(cx.debug_bounds("approval-diff").is_some(), "the diff is drawn");
    assert!(
        cx.debug_bounds("approval-view-all").is_none(),
        "a diff that fits needs no View all"
    );
    assert!(
        cx.debug_bounds("approval-diff-fade").is_none(),
        "a diff that fits has no fade"
    );
    assert!(not_shown(cx).is_empty(), "a diff that fits says nothing is hidden");
}

#[gpui::test]
fn a_new_ask_under_a_reused_id_shows_its_own_change(cx: &mut gpui::TestAppContext) {
    // Ask ids can repeat within a session (the fake's `perm-1`, a provider counting its requests); the card must
    // never show an older ask's lines under a newer one's header.
    let short = json!({
        "file_path": "/tmp/skyelab-test/src/lib.rs",
        "old_string": "let a = 1;",
        "new_string": "let a = 2;",
    });
    let (_f, thread, cx) = draw_in("Edit", short, cx);
    assert!(not_shown(cx).is_empty(), "the first ask fits");
    let long = json!({"file_path": "/tmp/skyelab-test/src/new.rs", "content": lines("w", 12)});
    let frames = seed(&thread, "Write", long, cx);
    assert!(frames > 0, "STALE_MEASURE: the new ask is measured, not the old one's box");
    let said = not_shown(cx);
    assert_eq!(said.len(), 1, "STALE_DIFF: the Write drew the Edit's two rows: {said:?}");
}
