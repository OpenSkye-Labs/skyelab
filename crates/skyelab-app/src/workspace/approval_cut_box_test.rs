//! Acceptance (#107): an approval's command box and JSON box say when they cut something off, as the diff box does
//! since #105: a fade, "N more lines not shown" (a Label, so a screen reader reads it) and View all, which opens the
//! whole text. A box that fits shows none of it, and the box never builds more than its preview.

use super::thread::ThreadView;
use super::thread_model::{ApprovalItem, Item};
use super::worktree_thread_test::{Fixture, fixture, open_thread_with};
use crate::ui::test_support::snapshots;
use gpui::{Entity, Modifiers, VisualTestContext};
use serde_json::{Value, json};

/// Draws one waiting approval of `tool` with input `raw` (summary `summary`) as the thread's only row, plus the frame
/// a measuring card asks for.
fn draw<'a>(
    tool: &str,
    summary: &str,
    raw: Value,
    cx: &'a mut gpui::TestAppContext,
) -> (Fixture, Entity<ThreadView>, &'a mut VisualTestContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx);
    thread.update(cx, |v, cx| {
        v.items = crate::workspace::thread_model::Items::from(vec![Item::Approval(ApprovalItem {
            id: "perm-1".into(),
            tool: tool.into(),
            summary: summary.into(),
            input: serde_json::to_string_pretty(&raw).expect("json"),
            raw,
            decision: None,
            rule: None,
        })]);
        v.lists.reset(1, cx);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    (f, thread, cx)
}

/// The accessible names of the card's "N more lines not shown" notes.
fn not_shown(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| snapshots(window))
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .filter(|l| l.contains("not shown"))
        .collect()
}

/// A heredoc command of `n` body lines, its last line `last-line-marker`.
fn heredoc(n: usize) -> String {
    let body: Vec<String> = (1..n).map(|i| format!("line {i} of the notes")).collect();
    format!("cat > notes.md <<'END'\n{}\nlast-line-marker\nEND", body.join("\n"))
}

/// A JSON input of 60 fields, more than 4,000 characters pretty-printed, whose last field is `zz_last`.
fn big_input() -> Value {
    let mut map = serde_json::Map::new();
    for i in 0..59 {
        map.insert(format!("field_{i:02}"), json!(format!("value {i} {}", "x".repeat(60))));
    }
    map.insert("zz_last".into(), json!("the end of the input"));
    Value::Object(map)
}

/// The card says how much it doesn't show, with a fade (`fade`) and View all, and View all opens a dialog whose
/// last row holds `marker`.
fn offers_view_all(cx: &mut VisualTestContext, fade: &'static str, total: usize, marker: &str) {
    offers_view_all_at_least(cx, fade, total, total.saturating_sub(20), marker);
}

/// [`offers_view_all`], with the note saying at least `least` lines (the box builds at most 20, so it can't say
/// fewer than the rest).
fn offers_view_all_at_least(
    cx: &mut VisualTestContext,
    fade: &'static str,
    total: usize,
    least: usize,
    marker: &str,
) {
    let said = not_shown(cx);
    let [note] = &said[..] else {
        panic!("HIDDEN_ROWS_UNSAID: one note a screen reader reads too: {said:?}")
    };
    let count: usize = note
        .split(' ')
        .next()
        .and_then(|n| n.replace(',', "").parse().ok())
        .unwrap_or_else(|| panic!("the note counts the lines: {note:?}"));
    assert!(count > 0 && count < total && note.ends_with(" not shown"), "{note:?}");
    assert!(count >= least, "UNDER_COUNT: {note:?} for {total} lines, at least {least} unbuilt");
    assert!(cx.debug_bounds(fade).is_some(), "HIDDEN_ROWS_NO_FADE: the cut is marked");
    let all = cx
        .debug_bounds("approval-view-all")
        .expect("HIDDEN_ROWS_NO_VIEW_ALL: the rest is one click away");
    cx.simulate_click(all.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("approval-view-all-dialog").is_some(),
        "View all opens the whole text"
    );
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    let row: &'static str = format!("diff-viewer-code-{}", total - 1).leak();
    assert!(cx.debug_bounds(row).is_some(), "VIEW_ALL_CUT: the last line can be read: {row}");
    let text = cx.update(|window, _| snapshots(window));
    assert!(
        text.iter().any(|s| s.label().is_some_and(|l| l.contains(marker))
            || s.value().is_some_and(|v| v.contains(marker))),
        "VIEW_ALL_CUT: the dialog holds {marker:?}"
    );
}

#[gpui::test]
fn long_command_says_its_cut(cx: &mut gpui::TestAppContext) {
    let command = heredoc(40);
    let total = command.lines().count();
    let raw = json!({"command": command, "description": "Write the notes file"});
    // The summary the agent gives it: with any other the card shows the input as JSON.
    let summary = skyelab_agent::summary(&raw);
    let (_f, _t, cx) = draw("Bash", &summary, raw, cx);
    assert!(cx.debug_bounds("approval-json").is_none(), "a plain command, not JSON");
    assert!(cx.debug_bounds("approval-command").is_some(), "the command box is drawn");
    offers_view_all(cx, "approval-command-fade", total, "last-line-marker");
}

#[gpui::test]
fn long_json_says_its_cut_and_view_all_has_the_end(cx: &mut gpui::TestAppContext) {
    let raw = big_input();
    let pretty = serde_json::to_string_pretty(&raw).expect("json");
    assert!(pretty.chars().count() > 4000, "past the old 4,000-character clip");
    let (_f, _t, cx) = draw("mcp__demo__store", "store", raw, cx);
    offers_view_all(cx, "approval-json-fade", pretty.lines().count(), "the end of the input");
}

#[gpui::test]
fn a_box_that_fits_says_nothing(cx: &mut gpui::TestAppContext) {
    let raw = json!({"command": "ls", "description": "List"});
    let summary = skyelab_agent::summary(&raw);
    let (_f, _t, cx) = draw("Bash", &summary, raw, cx);
    assert!(cx.debug_bounds("approval-json").is_none(), "a plain command, not JSON");
    assert!(not_shown(cx).is_empty(), "a one-line command says nothing is hidden");
    assert!(cx.debug_bounds("approval-command-fade").is_none());
    assert!(cx.debug_bounds("approval-view-all").is_none());
}

#[gpui::test]
fn a_json_box_that_fits_says_nothing(cx: &mut gpui::TestAppContext) {
    let (_f, _t, cx) = draw("mcp__demo__store", "store", json!({"a": 1, "b": 2}), cx);
    assert!(cx.debug_bounds("approval-json").is_some(), "the JSON box is drawn");
    assert!(not_shown(cx).is_empty(), "a short JSON says nothing is hidden");
    assert!(cx.debug_bounds("approval-json-fade").is_none());
    assert!(cx.debug_bounds("approval-view-all").is_none());
}

#[gpui::test]
fn preview_builds_at_most_twenty_lines(cx: &mut gpui::TestAppContext) {
    let (_f, _t, cx) = draw("mcp__demo__store", "store", big_input(), cx);
    assert!(
        cx.debug_bounds("approval-json-line-19").is_some(),
        "the box builds its first 20 lines, one row each"
    );
    assert!(
        cx.debug_bounds("approval-json-line-20").is_none(),
        "PREVIEW_UNBOUNDED: line 21 of 62 is left to View all"
    );
}

#[gpui::test]
fn a_line_cut_short_counts_as_not_shown(cx: &mut gpui::TestAppContext) {
    // Three lines, the middle one past the 2,000 characters a box line builds, wrapping past the box's edge: it and
    // the `}` under it are not shown whole, each counted once.
    let raw = json!({"blob": format!("{}tail-marker", "y".repeat(5000))});
    let (_f, _t, cx) = draw("mcp__demo__store", "store", raw, cx);
    let said = not_shown(cx);
    assert_eq!(said, ["2 more lines not shown"], "CUT_LINE_MISCOUNTED");
}
