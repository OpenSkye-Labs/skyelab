//! Acceptance (#154): a side chat that follows a streamed reply still follows its end once the turn ends, whatever
//! frames land between the last delta, the final message (which merges the streamed rows, laid out shorter until
//! its parse lands) and the result (which folds the turn). The side chat draws the same timeline as the main thread,
//! so this is the main timeline's follow too.

use super::thread::ThreadView;
use super::thread_model::Record;
use super::timeline_smooth_follow_test::{frame, settle, wheel};
use super::worktree_thread_test::Fixture;
use gpui::{Entity, TestAppContext, VisualTestContext};
use skyelab_agent::{Block, Event};
use std::time::Duration;

/// Deltas shaped like the fake agent's `stream` reply (headings, list items, code blocks), with longer words.
fn delta(i: usize) -> String {
    if i.is_multiple_of(100) {
        format!("\n\n## Part {}\n\n", i / 100)
    } else if i.is_multiple_of(50) {
        "\n\n```rust\nfn tail(c: &mut Cursor) -> Field {\n    c.rest()\n}\n```\n\n".to_string()
    } else if i.is_multiple_of(10) {
        format!("\n- step {i} keeps the tail")
    } else {
        format!(" word{i} lorem ipsum")
    }
}

/// A side chat that answered its first question, settled at its end with motion on.
fn side_chat(cx: &mut TestAppContext) -> (Fixture, Entity<ThreadView>, &mut VisualTestContext) {
    use crate::workspace::thread::composer::Submit;
    use crate::workspace::worktree_thread_test::{fixture, open_thread_with, send, wait_until};
    let f = fixture();
    let (ws, thread, cx) = open_thread_with(&f, true, cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update_in(cx, |t, window, cx| {
        t.prompt
            .update(cx, |p, cx| p.set_value("/side why is it slow?", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    wait_until(cx, "the side chat's answer", |cx| {
        side.read_with(cx, |v, _| v.last_answer().is_some() && !v.turn_running())
    });
    cx.run_until_parked();
    settle(cx);
    (f, side, cx)
}

/// A turn of `deltas` streamed deltas with a frame after each but the last `lead`; returns the whole reply.
fn stream(side: &Entity<ThreadView>, deltas: usize, lead: usize, cx: &mut VisualTestContext) -> String {
    side.update(cx, |v, cx| {
        v.turns.store(1, std::sync::atomic::Ordering::SeqCst);
        v.push(&Record::Prompt("tell me more".into()), cx);
    });
    settle(cx);
    let mut full = String::new();
    for i in 0..deltas {
        let text = delta(i);
        full.push_str(&text);
        side.update(cx, |v, cx| {
            v.push(
                &Record::Agent(Event::Delta {
                    kind: skyelab_agent::DeltaKind::Text,
                    text,
                }),
                cx,
            )
        });
        cx.run_until_parked();
        if i + lead < deltas {
            frame(cx);
        }
    }
    full
}

fn reply(full: String) -> Record {
    Record::Agent(Event::Assistant {
        content: vec![Block::Text { text: full }],
    })
}

fn end_turn(side: &Entity<ThreadView>, cx: &mut VisualTestContext) {
    side.update(cx, |v, cx| {
        v.turns.store(0, std::sync::atomic::Ordering::SeqCst);
        v.push(
            &Record::Agent(Event::Result {
                is_error: false,
                duration_ms: 4200,
                total_cost_usd: 0.1,
                result: None,
                prompts: 1,
                usage: None,
                turn_cost_usd: None,
            }),
            cx,
        );
    });
}

/// Following the end, and Scroll to end shown, once the list has settled and the pill's 150 ms have passed.
fn settled(side: &Entity<ThreadView>, cx: &mut VisualTestContext) -> (bool, bool) {
    cx.run_until_parked();
    settle(cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    frame(cx);
    let following = side.read_with(cx, |v, _| v.lists.timeline(v.window).following());
    (following, cx.debug_bounds("scroll-to-end").is_some())
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn a_side_chat_follows_its_end_through_the_turns_end(cx: &mut TestAppContext) {
    let (_f, side, cx) = side_chat(cx);
    let mut failures = Vec::new();
    // `lead`: deltas with no frame before the end; `gap`: frames between the final message and the result.
    for (lead, gap) in (0..6).flat_map(|l| (0..3).map(move |g| (l, g))) {
        let full = stream(&side, 120 + 37 * lead, lead, cx);
        side.update(cx, |v, cx| v.push(&reply(full), cx));
        for _ in 0..gap {
            frame(cx);
        }
        end_turn(&side, cx);
        let (following, pill) = settled(&side, cx);
        if !following || pill {
            failures.push((lead, gap, following, pill));
        }
    }
    assert!(
        failures.is_empty(),
        "STOPPED_SHORT (lead, gap, following, pill): {failures:?}"
    );
}

/// Acceptance (#165): a wheel scroll up in the frame the final message merges the streamed rows keeps its place and
/// stops the follow; the merge must not put the reader back at the merged row's top.
#[cfg(unix)]
#[gpui::test]
fn a_wheel_up_as_the_turn_ends_still_stops_the_follow(cx: &mut TestAppContext) {
    let (_f, side, cx) = side_chat(cx);
    let full = stream(&side, 200, 2, cx);
    wheel(&side, 400., cx);
    side.update(cx, |v, cx| v.push(&reply(full), cx));
    end_turn(&side, cx);
    let (following, pill) = settled(&side, cx);
    assert!(
        !following && pill,
        "a wheel up with the turn's end was undone: following {following}, pill {pill}"
    );
}

/// The list's top in pixels from its first row.
fn px_top(side: &Entity<ThreadView>, cx: &mut VisualTestContext) -> f32 {
    side.read_with(cx, |v, _| -f32::from(v.own_list().scroll_px_offset_for_scrollbar().y))
}

/// Acceptance (#165): the reader who scrolled up as the final message merged the streamed rows stays where they
/// scrolled to once the merged row has its full height.
#[cfg(unix)]
#[gpui::test]
fn a_wheel_up_as_the_turn_ends_keeps_the_readers_place(cx: &mut TestAppContext) {
    let (_f, side, cx) = side_chat(cx);
    let full = stream(&side, 200, 2, cx);
    wheel(&side, 400., cx);
    let before = px_top(&side, cx);
    side.update(cx, |v, cx| v.push(&reply(full), cx));
    end_turn(&side, cx);
    settled(&side, cx);
    let after = px_top(&side, cx);
    assert!(
        (after - before).abs() <= 2.,
        "the reader moved from {before} to {after} px"
    );
}

/// The first streamed row of the running reply.
fn first_part(side: &Entity<ThreadView>, cx: &mut VisualTestContext) -> usize {
    side.read_with(cx, |v, _| {
        v.items
            .iter()
            .position(|i| matches!(i, super::thread_model::Item::Live { .. }))
            .expect("a streamed row")
    })
}

/// Acceptance (#165): a reader in a later streamed part (the reply was split while it streamed) lands on the same
/// text inside the merged row, not at its top.
#[cfg(unix)]
#[gpui::test]
fn a_wheel_up_into_a_later_part_keeps_the_readers_place(cx: &mut TestAppContext) {
    let (_f, side, cx) = side_chat(cx);
    let full = stream(&side, 600, 2, cx);
    wheel(&side, 80., cx);
    let first = first_part(&side, cx);
    let reader = side.read_with(cx, |v, _| v.own_list().logical_scroll_top().item_ix);
    assert!(reader > first, "the reader ({reader}) is in a later part than {first}");
    let before = px_top(&side, cx);
    side.update(cx, |v, cx| v.push(&reply(full), cx));
    end_turn(&side, cx);
    let (following, pill) = settled(&side, cx);
    let after = px_top(&side, cx);
    assert!(
        (after - before).abs() <= 2. && !following && pill,
        "the reader moved from {before} to {after} px (following {following}, pill {pill})"
    );
}

/// A final message with a thinking block and the text (the ACP drivers' flush at the prompt's end) keeps the reader
/// too: the merged row is found by its run, not by the message's shape.
#[cfg(unix)]
#[gpui::test]
fn a_wheel_up_as_a_thinking_turn_ends_keeps_the_readers_place(cx: &mut TestAppContext) {
    let (_f, side, cx) = side_chat(cx);
    let mut thinking = String::new();
    let push = |kind, text: String, cx: &mut VisualTestContext| {
        side.update(cx, |v, cx| {
            v.push(&Record::Agent(Event::Delta { kind, text }), cx)
        });
        cx.run_until_parked();
        frame(cx);
    };
    side.update(cx, |v, cx| {
        v.turns.store(1, std::sync::atomic::Ordering::SeqCst);
        v.push(&Record::Prompt("tell me more".into()), cx);
    });
    for i in 0..5 {
        let t = format!("considering {i}. ");
        thinking.push_str(&t);
        push(skyelab_agent::DeltaKind::Thinking, t, cx);
    }
    let full: String = (0..200).map(delta).collect();
    for i in 0..200 {
        push(skyelab_agent::DeltaKind::Text, delta(i), cx);
    }
    wheel(&side, 400., cx);
    // The thinking row above settles to another height, so the reader is measured inside the reply's run.
    let (start, before) = side.read_with(cx, |v, _| {
        let list = v.own_list();
        let top = list.logical_scroll_top();
        let start = super::timeline_list::live_run_start(&v.items, top.item_ix).expect("in the reply");
        (start, super::timeline_list::within(list, start, top).offset_in_item)
    });
    side.update(cx, |v, cx| {
        let content = vec![Block::Thinking { thinking }, Block::Text { text: full }];
        v.push(&Record::Agent(Event::Assistant { content }), cx)
    });
    end_turn(&side, cx);
    let (following, pill) = settled(&side, cx);
    let after = side.read_with(cx, |v, _| v.own_list().logical_scroll_top());
    assert!(
        after.item_ix == start && (after.offset_in_item - before).abs() <= gpui::px(2.) && !following && pill,
        "the reader moved from {before:?} into row {start} to {after:?} (following {following}, pill {pill})"
    );
}
