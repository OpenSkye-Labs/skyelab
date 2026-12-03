//! Acceptance (#252): opening a disclosure keeps its header where the reader clicked it. With the timeline at its
//! end (following it), opening "Worked for …" or a long shell row pushed the rows it opened in from below and its own
//! header, collapse control and all, above the view's top. T3 anchors the scroll on the clicked header.

use super::thread::ThreadView;
use super::thread_model::{Item, Record};
use super::timeline_smooth_follow_test::{frame, settle, thread_with};
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_agent::{Block, Event};

fn tool(id: &str, lines: usize) -> [Record; 2] {
    [
        Record::Agent(Event::Assistant {
            content: vec![Block::ToolUse {
                id: id.into(),
                name: "Bash".into(),
                input: serde_json::json!({"command": format!("run {id}"), "description": "Run it"}),
            }],
        }),
        Record::Agent(Event::User {
            content: vec![Block::ToolResult {
                tool_use_id: id.into(),
                content: serde_json::json!("output line\n".repeat(lines)),
                is_error: false,
                edit_start: None,
            }],
        }),
    ]
}

fn push_all(view: &Entity<ThreadView>, records: Vec<Record>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        for r in &records {
            v.push(r, cx);
        }
    });
    cx.run_until_parked();
    settle(cx);
}

fn top_of(view: &Entity<ThreadView>, ix: usize, cx: &mut VisualTestContext) -> Option<f32> {
    view.read_with(cx, |v, _| v.own_list().bounds_for_item(ix).map(|b| f32::from(b.top())))
}

fn view_top(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> f32 {
    view.read_with(cx, |v, _| f32::from(v.own_list().viewport_bounds().top()))
}

/// Toggles `key` open and checks row `header`: where it was on the first frame, and never above the view later.
fn opens_in_place(view: &Entity<ThreadView>, key: &str, header: usize, cx: &mut VisualTestContext) {
    assert!(
        view.read_with(cx, |v, _| v.own_list().is_following_tail()),
        "the list follows its end before the click"
    );
    let before = top_of(view, header, cx).expect("the header is drawn");
    view.update(cx, |v, cx| v.toggle_tool(key, cx));
    cx.run_until_parked();
    let first = top_of(view, header, cx);
    assert!(
        first.is_some_and(|t| (t - before).abs() <= 1.),
        "the header moved from {before} to {first:?} when it opened"
    );
    let vp_top = view_top(view, cx);
    for _ in 0..60 {
        let asked = frame(cx);
        let t = top_of(view, header, cx);
        assert!(
            t.is_some_and(|t| t >= vp_top - 1. && t <= before + 1.),
            "the header left the view or dropped: {t:?} (view top {vp_top}, before {before})"
        );
        if asked == 0 {
            break;
        }
    }
}

fn shell_row_opens_in_place(hold: bool, cx: &mut TestAppContext) {
    let (_f, view, cx) = thread_with(hold, cx);
    let ix = view.read_with(cx, |v, _| v.own_list().item_count());
    push_all(&view, tool("toolu_long", 60).into(), cx);
    opens_in_place(&view, "toolu_long", ix, cx);
}

#[gpui::test]
fn a_shell_row_opened_at_the_end_keeps_its_header(cx: &mut TestAppContext) {
    shell_row_opens_in_place(false, cx);
}

#[gpui::test]
fn a_shell_row_opened_at_the_end_mid_turn_keeps_its_header(cx: &mut TestAppContext) {
    shell_row_opens_in_place(true, cx);
}

#[gpui::test]
fn worked_for_opened_at_the_end_keeps_its_header(cx: &mut TestAppContext) {
    let (_f, view, cx) = thread_with(false, cx);
    let mut turn = vec![Record::Prompt("do the work".into())];
    for n in 0..8 {
        turn.extend(tool(&format!("toolu_{n}"), 20));
    }
    turn.push(Record::Agent(Event::Assistant {
        content: vec![Block::Text { text: "All done.".into() }],
    }));
    turn.push(Record::Agent(Event::Result {
        is_error: false,
        duration_ms: 97_300,
        total_cost_usd: 0.1,
        result: None,
        prompts: 1,
        usage: None,
        turn_cost_usd: None,
    }));
    push_all(&view, turn, cx);
    let (key, header) = view.read_with(cx, |v, _| {
        let items = super::thread_items::ItemsView::items(v);
        let done = (0..items.len())
            .rev()
            .find(|&i| matches!(items[i], Item::Done { .. }))
            .expect("the turn ended");
        let head = super::timeline_fold::fold_head(items, done).expect("the work folded");
        (super::timeline_fold::fold_key(items, done), head)
    });
    opens_in_place(&view, &key, header, cx);
}
