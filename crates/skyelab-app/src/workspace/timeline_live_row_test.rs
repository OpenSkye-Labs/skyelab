//! Acceptance (#331): a running turn folds its work into one live row naming its latest call; an opened fold shows
//! its rows in a box capped at `FOLD_BOX_MAX`; the turn's end swaps the live row for its "Worked for" line at the
//! same height; a stopped turn folds too.

use super::thread::ThreadView;
use super::thread_model::Record;
use super::timeline_fold::{FOLD_BOX_MAX, Fold, fold_key_of, live_label};
use super::timeline_smooth_follow_test::{running_thread, settle};
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_agent::{Block, Event};

fn tool(id: &str) -> [Record; 2] {
    [
        Record::Agent(Event::Assistant {
            content: vec![Block::ToolUse {
                id: id.into(),
                name: "Bash".into(),
                input: serde_json::json!({"command": format!("run {id}")}),
            }],
        }),
        Record::Agent(Event::User {
            content: vec![Block::ToolResult {
                tool_use_id: id.into(),
                content: serde_json::json!("output line\n".repeat(3)),
                is_error: false,
                edit_start: None,
            }],
        }),
    ]
}

fn result(is_error: bool) -> Record {
    Record::Agent(Event::Result {
        is_error,
        duration_ms: 4200,
        total_cost_usd: 0.1,
        result: is_error.then(|| "interrupted".into()),
        prompts: 1,
        usage: None,
        turn_cost_usd: None,
    })
}

fn push_all(view: &Entity<ThreadView>, records: impl IntoIterator<Item = Record>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| records.into_iter().for_each(|r| v.push(&r, cx)));
    cx.run_until_parked();
    settle(cx);
}

fn height(view: &Entity<ThreadView>, ix: usize, cx: &mut VisualTestContext) -> Option<f32> {
    view.read_with(cx, |v, _| v.own_list().bounds_for_item(ix).map(|b| f32::from(b.size.height)))
}

/// A turn of `n` calls; returns the first call's row.
fn turn(view: &Entity<ThreadView>, n: usize, cx: &mut VisualTestContext) -> usize {
    let first = view.read_with(cx, |v, _| v.items.len()) + 1;
    let mut records = vec![Record::Prompt("do the work".into())];
    (0..n).for_each(|k| records.extend(tool(&format!("toolu_{k}"))));
    push_all(view, records, cx);
    first
}

#[gpui::test]
fn a_running_turn_shows_one_live_row_naming_its_latest_call(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let first = turn(&view, 3, cx);
    assert!(cx.debug_bounds("live-work").is_some(), "no live row");
    let label = view.read_with(cx, |v, _| live_label(v));
    assert!(label.contains("run toolu_2"), "names the latest call: {label}");
    assert!(height(&view, first, cx).is_some_and(|h| h > 10.), "the live row stands at the first call");
    for ix in first + 1..first + 3 {
        assert_eq!(height(&view, ix, cx), Some(0.), "row {ix} folds into the live row");
    }
    assert!(cx.debug_bounds("fold-box").is_none(), "closed until asked");
}

#[gpui::test]
fn an_opened_fold_is_a_capped_box_that_keeps_the_newest_call_in_view(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let first = turn(&view, 2, cx);
    view.update(cx, |v, cx| {
        let key = fold_key_of(&v.items, Fold::Live);
        v.toggle_tool(&key, cx);
    });
    push_all(&view, (2..40).flat_map(|k| tool(&format!("toolu_{k}"))), cx);
    let b = cx.debug_bounds("fold-box").expect("the opened live row shows its box");
    assert!(f32::from(b.size.height) <= f32::from(FOLD_BOX_MAX) + 0.5, "not capped: {b:?}");
    assert!(f32::from(b.size.height) > 200., "the box holds the rows: {b:?}");
    assert!(cx.debug_bounds("fold-box-fade-top").is_some(), "rows hide above: a top fade");
    assert!(cx.debug_bounds("fold-box-fade-bottom").is_none(), "stuck to its newest call");
    for ix in first + 1..first + 40 {
        assert_eq!(height(&view, ix, cx).unwrap_or(0.), 0., "row {ix} draws in the box, not the list");
    }
}

#[gpui::test]
fn the_turn_end_swaps_the_live_row_for_its_line_at_one_height(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let first = turn(&view, 3, cx);
    let live = height(&view, first, cx).expect("drawn");
    push_all(&view, [result(false)], cx);
    assert!(cx.debug_bounds("live-work").is_none());
    assert!(cx.debug_bounds("turn-fold").is_some(), "the finished line heads the work");
    assert_eq!(height(&view, first, cx), Some(live), "the line moved what's under it");
}

#[gpui::test]
fn a_stopped_turn_folds_its_work(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    view.update(cx, |v, _| v.session = None);
    let first = turn(&view, 3, cx);
    assert_eq!(height(&view, first + 1, cx).map(|h| h > 0.), Some(true), "not live: rows show");
    push_all(&view, [result(true)], cx);
    assert!(cx.debug_bounds("turn-fold").is_some(), "the stopped turn folds");
    assert_eq!(height(&view, first + 1, cx).unwrap_or(0.), 0.);
}

#[gpui::test]
fn an_opened_live_box_stays_open_when_its_turn_ends(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    turn(&view, 14, cx);
    view.update(cx, |v, cx| {
        let key = fold_key_of(&v.items, Fold::Live);
        v.toggle_tool(&key, cx);
    });
    push_all(&view, [], cx);
    let before = cx.debug_bounds("fold-box").expect("the opened live row shows its box");
    push_all(&view, [result(false)], cx);
    let after = cx.debug_bounds("fold-box");
    assert!(
        after.is_some(),
        "LIVE_BOX_CLOSED_AT_TURN_END: the box the reader opened ({before:?}) vanished when the turn finished"
    );
    assert!(cx.debug_bounds("fold-box-fade-top").is_some(), "the rows overflow the box");
    assert!(
        cx.debug_bounds("fold-box-fade-bottom").is_none(),
        "the box the reader followed at its end jumped away from it"
    );
}

#[gpui::test]
fn find_scrolls_a_match_deep_in_a_fold_box_into_view(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    view.update(cx, |v, _| v.session = None);
    turn(&view, 40, cx);
    let needle = Record::Agent(Event::Assistant {
        content: vec![Block::ToolUse {
            id: "toolu_needle".into(),
            name: "Bash".into(),
            input: serde_json::json!({"command": "grep haystackneedle"}),
        }],
    });
    push_all(&view, [needle, Record::Agent(Event::Assistant {
        content: vec![Block::Text { text: "Done.".into() }],
    }), result(false)], cx);
    view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    let m = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    cx.simulate_keystrokes(&format!("{m}-f"));
    cx.run_until_parked();
    cx.simulate_keystrokes("h a y s t a c k n e e d l e");
    cx.run_until_parked();
    settle(cx);
    let boxed = cx.debug_bounds("fold-box").expect("find opened the fold");
    let hit = cx.debug_bounds("find-active").expect("the match is drawn");
    assert!(
        hit.top() >= boxed.top() && hit.bottom() <= boxed.bottom() + gpui::px(1.),
        "the match is outside its box's view: {hit:?} in {boxed:?}"
    );
}
