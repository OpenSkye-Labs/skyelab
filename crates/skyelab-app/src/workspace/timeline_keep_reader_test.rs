//! Acceptance: what the reader is looking at stays put. A finished turn folding its work into "Worked for …"
//! doesn't move the reply being read; a row changing above the viewport doesn't move the rows in view; expanding a
//! tool row near the bottom scrolls its body into view on a glide (a jump under Reduce Motion).

use super::thread::ThreadView;
use super::thread_model::Record;
use super::timeline_smooth_follow_test::{frame, running_thread, settle, thread_with};
use super::*;
use gpui::{ListOffset, TestAppContext, VisualTestContext, px};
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

fn reply(lines: usize) -> Record {
    Record::Agent(Event::Assistant {
        content: vec![Block::Text {
            text: (0..lines).map(|n| format!("Reply paragraph {n}.\n\n")).collect(),
        }],
    })
}

fn done() -> Record {
    Record::Agent(Event::Result {
        is_error: false,
        duration_ms: 4200,
        total_cost_usd: 0.1,
        result: None,
        prompts: 1,
        usage: None,
        turn_cost_usd: None,
    })
}

/// Row `ix`'s top on screen, `None` while it isn't drawn.
fn top_of(view: &Entity<ThreadView>, ix: usize, cx: &mut VisualTestContext) -> Option<f32> {
    view.read_with(cx, |v, _| v.own_list().bounds_for_item(ix).map(|b| f32::from(b.top())))
}

fn push_all(view: &Entity<ThreadView>, records: impl IntoIterator<Item = Record>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        for r in records {
            v.push(&r, cx);
        }
    });
    cx.run_until_parked();
    settle(cx);
}

/// A turn of six tool rows and a reply, the reader scrolled so the first tool row is at the view's top, `offset` px
/// into it, and the reply starts below the work. Returns the reply's row.
fn reading_under_work_at(view: &Entity<ThreadView>, offset: f32, cx: &mut VisualTestContext) -> usize {
    let start = view.read_with(cx, |v, _| v.own_list().item_count());
    let mut turn = vec![Record::Prompt("do the work".into())];
    for n in 0..6 {
        turn.extend(tool(&format!("toolu_{n}"), 3));
    }
    turn.push(reply(12));
    push_all(view, turn, cx);
    let reply_ix = view.read_with(cx, |v, _| v.own_list().item_count()) - 1;
    // The first tool row (after the prompt) at the viewport's top: all the work above the reply, its start in view.
    view.update(cx, |v, cx| {
        v.own_list().scroll_to(ListOffset {
            item_ix: start + 1,
            offset_in_item: px(offset),
        });
        cx.notify();
    });
    cx.run_until_parked();
    settle(cx);
    assert!(top_of(view, reply_ix, cx).is_some(), "the reply is in view");
    reply_ix
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn the_turn_end_fold_keeps_the_reply_where_the_reader_sees_it(cx: &mut TestAppContext) {
    fold_keeps_the_reply(0., cx);
}

#[cfg(unix)]
#[gpui::test]
fn the_turn_end_fold_keeps_the_reply_with_the_reader_mid_row(cx: &mut TestAppContext) {
    fold_keeps_the_reply(20., cx);
}

fn fold_keeps_the_reply(offset: f32, cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    // A turn this view didn't see run (no live row folded it as it went): its rows fold only at its end.
    view.update(cx, |v, _| v.session = None);
    let reply_ix = reading_under_work_at(&view, offset, cx);
    let before = top_of(&view, reply_ix, cx).expect("drawn");
    view.update(cx, |v, cx| v.push(&done(), cx));
    cx.run_until_parked();
    let mut tops = vec![top_of(&view, reply_ix, cx)];
    for _ in 0..20 {
        let asked = frame(cx);
        tops.push(top_of(&view, reply_ix, cx));
        if asked == 0 {
            break;
        }
    }
    for t in &tops {
        let t = t.unwrap_or_else(|| panic!("the reply left the view: {tops:?}"));
        assert!((t - before).abs() <= 1., "the reply moved from {before}: {tops:?}");
    }
}

#[cfg(unix)]
#[gpui::test]
fn the_turn_end_fold_at_the_end_never_shows_older_rows(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let mut turn = vec![Record::Prompt("do the work".into())];
    for n in 0..6 {
        turn.extend(tool(&format!("toolu_{n}"), 3));
    }
    turn.push(reply(4));
    push_all(&view, turn, cx);
    let reply_ix = view.read_with(cx, |v, _| v.own_list().item_count()) - 1;
    let before = top_of(&view, reply_ix, cx).expect("the reply is in view at the end");
    view.update(cx, |v, cx| v.push(&done(), cx));
    cx.run_until_parked();
    let mut tops = vec![top_of(&view, reply_ix, cx)];
    for _ in 0..20 {
        let asked = frame(cx);
        tops.push(top_of(&view, reply_ix, cx));
        if asked == 0 {
            break;
        }
    }
    // The turn's divider lands under the reply, so the reply may rise by that row; it never drops or leaves.
    for t in &tops {
        let t = t.unwrap_or_else(|| panic!("the reply left the view: {tops:?}"));
        assert!(t <= before + 1., "older rows pushed the reply down from {before}: {tops:?}");
    }
}

#[cfg(unix)]
#[gpui::test]
fn a_row_growing_above_the_view_leaves_the_rows_in_view_still(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let first = view.read_with(cx, |v, _| v.own_list().item_count());
    push_all(&view, tool("toolu_above", 40), cx);
    let tool_ix = first; // the tool row (its result joins it)
    push_all(&view, (0..30).map(|n| Record::Prompt(format!("after {n}"))), cx);
    let reader = view.read_with(cx, |v, _| v.own_list().item_count()) - 10;
    view.update(cx, |v, cx| {
        v.own_list().scroll_to(ListOffset {
            item_ix: reader,
            offset_in_item: px(0.),
        });
        cx.notify();
    });
    cx.run_until_parked();
    settle(cx);
    assert!(top_of(&view, tool_ix, cx).is_none(), "the tool row is above the view");
    let before = top_of(&view, reader, cx).expect("drawn");
    view.update(cx, |v, cx| v.toggle_tool("toolu_above", cx));
    cx.run_until_parked();
    rows_in_view_stay(&view, reader, before, cx);
}

/// Row `reader` stays at `before` (within 1 px) now and after every frame until nothing moves.
fn rows_in_view_stay(view: &Entity<ThreadView>, reader: usize, before: f32, cx: &mut VisualTestContext) {
    for _ in 0..20 {
        let t = top_of(view, reader, cx).expect("still drawn");
        assert!((t - before).abs() <= 1., "the row in view moved from {before} to {t}");
        if frame(cx) == 0 {
            let t = top_of(view, reader, cx).expect("still drawn");
            assert!((t - before).abs() <= 1., "the row in view moved from {before} to {t}");
            return;
        }
    }
}

#[cfg(unix)]
#[gpui::test]
fn a_row_growing_above_the_view_under_reduce_motion_leaves_the_rows_in_view_still(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    push_all(&view, tool("toolu_above", 40), cx);
    push_all(&view, (0..30).map(|n| Record::Prompt(format!("after {n}"))), cx);
    let reader = view.read_with(cx, |v, _| v.own_list().item_count()) - 10;
    view.update(cx, |v, cx| {
        v.own_list().scroll_to(ListOffset {
            item_ix: reader,
            offset_in_item: px(0.),
        });
        cx.notify();
    });
    cx.run_until_parked();
    settle(cx);
    let before = top_of(&view, reader, cx).expect("drawn");
    view.update(cx, |v, cx| v.toggle_tool("toolu_above", cx));
    cx.run_until_parked();
    rows_in_view_stay(&view, reader, before, cx);
}

/// A turn's work folding above the view while the reader is far down its long reply leaves the rows in view still.
#[cfg(unix)]
#[gpui::test]
fn a_fold_above_the_view_leaves_the_rows_in_view_still(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let mut turn = vec![Record::Prompt("do the work".into())];
    for n in 0..6 {
        turn.extend(tool(&format!("toolu_{n}"), 3));
    }
    turn.push(reply(80));
    push_all(&view, turn, cx);
    let reply_ix = view.read_with(cx, |v, _| v.own_list().item_count()) - 1;
    view.update(cx, |v, cx| {
        v.own_list().scroll_to(ListOffset {
            item_ix: reply_ix,
            offset_in_item: px(900.),
        });
        cx.notify();
    });
    cx.run_until_parked();
    settle(cx);
    assert!(top_of(&view, reply_ix - 1, cx).is_none(), "the work is above the view");
    let before = top_of(&view, reply_ix, cx).expect("drawn");
    view.update(cx, |v, cx| v.push(&done(), cx));
    cx.run_until_parked();
    rows_in_view_stay(&view, reply_ix, before, cx);
}

/// A tool row at the bottom of the view, the reader just off the end; returns (row, the bottom of what shows: the
/// floating composer covers the viewport below it).
fn tool_row_at_the_bottom(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> (usize, f32) {
    let ix = view.read_with(cx, |v, _| v.own_list().item_count());
    push_all(view, tool("toolu_open", 40), cx);
    view.update(cx, |v, cx| {
        // The running turn folds its calls into its live row: open it, so the call shows in its box.
        let key = super::timeline_fold::fold_key_of(&v.items, super::timeline_fold::Fold::Live);
        v.toggle_tool(&key, cx);
    });
    push_all(view, [], cx);
    view.update(cx, |v, cx| {
        v.own_list().scroll_by(px(-30.));
        cx.notify();
    });
    cx.run_until_parked();
    settle(cx);
    let stack = cx.debug_bounds("composer-stack").expect("the composer floats");
    (ix, f32::from(stack.top()))
}

fn bottom_of(view: &Entity<ThreadView>, ix: usize, cx: &mut VisualTestContext) -> f32 {
    view.read_with(cx, |v, _| f32::from(v.own_list().bounds_for_item(ix).expect("drawn").bottom()))
}

#[cfg(unix)]
#[gpui::test]
fn expanding_a_row_at_the_bottom_glides_its_body_into_view(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let (ix, vp_bottom) = tool_row_at_the_bottom(&view, cx);
    view.update(cx, |v, cx| v.toggle_tool("toolu_open", cx));
    cx.run_until_parked();
    let first = bottom_of(&view, ix, cx);
    assert!(first > vp_bottom + 100., "the body didn't open below the view");
    let mut bottoms = vec![first];
    for _ in 0..60 {
        let asked = frame(cx);
        bottoms.push(bottom_of(&view, ix, cx));
        if asked == 0 {
            break;
        }
    }
    let top = top_of(&view, ix, cx).expect("drawn");
    let vp_top = view.read_with(cx, |v, _| f32::from(v.own_list().viewport_bounds().top()));
    let end = *bottoms.last().expect("frames");
    assert!(end <= vp_bottom + 1. || top <= vp_top + 1., "not revealed: {bottoms:?}");
    assert!(bottoms.len() >= 6, "revealed in under 5 frames: {bottoms:?}");
    for w in bottoms.windows(2) {
        assert!(w[1] <= w[0] + 0.5, "it moved back: {bottoms:?}");
    }
    assert!(top >= vp_top - 1., "the row's top went out of view");
}

#[cfg(unix)]
#[gpui::test]
fn expanding_under_reduce_motion_reveals_at_once(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let (ix, vp_bottom) = tool_row_at_the_bottom(&view, cx);
    view.update(cx, |v, cx| v.toggle_tool("toolu_open", cx));
    cx.run_until_parked();
    frame(cx); // the reveal reads the opened row's height after the draw that laid it out
    let top = top_of(&view, ix, cx).expect("drawn");
    let vp_top = view.read_with(cx, |v, _| f32::from(v.own_list().viewport_bounds().top()));
    assert!(bottom_of(&view, ix, cx) <= vp_bottom + 1. || top <= vp_top + 1., "not revealed");
    assert_eq!(frame(cx), 0, "a jump asks for no more frames");
}

/// The reveal isn't tied to a running turn: expanding a row after the turn ended glides it into view too.
#[cfg(unix)]
#[gpui::test]
fn expanding_a_row_with_no_turn_running_glides_its_body_into_view(cx: &mut TestAppContext) {
    let (_f, view, cx) = thread_with(false, cx);
    let (ix, vp_bottom) = tool_row_at_the_bottom(&view, cx);
    view.update(cx, |v, cx| v.toggle_tool("toolu_open", cx));
    cx.run_until_parked();
    let vp_top = view.read_with(cx, |v, _| f32::from(v.own_list().viewport_bounds().top()));
    let mut bottoms = vec![bottom_of(&view, ix, cx)];
    for _ in 0..60 {
        let asked = frame(cx);
        bottoms.push(bottom_of(&view, ix, cx));
        let top = top_of(&view, ix, cx).expect("drawn");
        assert!(top >= vp_top - 1., "the row's top went out of view");
        if asked == 0 {
            break;
        }
    }
    let top = top_of(&view, ix, cx).expect("drawn");
    let end = *bottoms.last().expect("frames");
    assert!(end <= vp_bottom + 1. || top <= vp_top + 1., "not revealed: {bottoms:?}");
    assert!(bottoms.len() >= 6, "revealed in under 5 frames: {bottoms:?}");
    for w in bottoms.windows(2) {
        assert!(w[1] <= w[0] + 0.5, "it moved back: {bottoms:?}");
    }
}

/// The approval card above the composer fades in once (docs/gpui/animation.md: what appears fades in).
#[cfg(unix)]
#[gpui::test]
fn the_approval_card_fades_in(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let ask = Record::Agent(Event::Permission {
        id: "perm-1".into(),
        tool: "Bash".into(),
        input: serde_json::json!({"command": "make deploy"}),
    });
    view.update(cx, |v, cx| v.push(&ask, cx));
    cx.run_until_parked();
    let first = dock_ink(cx);
    settle(cx);
    let settled = dock_ink(cx);
    assert!(settled > 0., "the card drew nothing");
    assert!(first < settled * 0.8, "the card popped in at full ink: {first} then {settled}");
    // A redraw of the same ask doesn't fade it again.
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(dock_ink(cx) >= settled * 0.99, "the same card faded again");
    // The next ask, once this one is answered, fades in again.
    let resolved = Record::Agent(Event::PermissionResolved {
        id: "perm-1".into(),
        decision: skyelab_agent::Decision::AllowOnce,
        rule: None,
        answers: None,
    });
    let next = Record::Agent(Event::Permission {
        id: "perm-2".into(),
        tool: "Bash".into(),
        input: serde_json::json!({"command": "make test"}),
    });
    view.update(cx, |v, cx| {
        v.push(&resolved, cx);
        v.push(&next, cx);
    });
    cx.run_until_parked();
    assert!(dock_ink(cx) < settled * 0.8, "the next ask popped in at full ink");
}

/// The most opaque background painted inside the approval dock.
fn dock_ink(cx: &mut VisualTestContext) -> f32 {
    let dock = cx.debug_bounds("ask-dock").expect("the dock shows");
    cx.update(|window, _| {
        let s = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter(|q| {
                let b = q.bounds;
                let (x, y) = (b.origin.x.as_f32() / s, b.origin.y.as_f32() / s);
                x >= f32::from(dock.left()) - 1.
                    && y >= f32::from(dock.top()) - 1.
                    && x <= f32::from(dock.right())
                    && y <= f32::from(dock.bottom())
            })
            .filter_map(|q| q.background.as_solid().map(|c| c.a))
            .fold(0., f32::max)
    })
}
