//! Acceptance (.agent/plans/2026-11-30-t3-chat-feel.md), criteria 6 and 7 (issue #117) in the app.
//! - A reply that arrives as one complete message, with no streamed deltas before it, fades in over T3's 600 ms
//!   (its blocks together, as T3's newly inserted blocks do) instead of popping in whole, then stops redrawing.
//!   Its markdown view still redraws 400-550 ms after it lands (the fade ticks on the executor's clock): the follow
//!   glide (~250 ms) and the row's appear fade (~100 ms) are over by then. Reduce Motion shows it at once.
//! - The thread has no turn running, so the "Working for" tick (once a second) doesn't redraw the rows.
//! - In a streamed reply, a block that starts after the first one has faded gets a fade of its own.

use super::thread::ThreadView;
use super::thread_model::Record;
use super::timeline_smooth_follow_test::{frame, thread_with};
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_agent::{DeltaKind, Event};

fn whole(text: &str) -> Record {
    Record::Agent(skyelab_agent::Event::Assistant {
        content: vec![skyelab_agent::Block::Text {
            text: text.to_owned(),
        }],
    })
}

fn delta(text: &str) -> Record {
    Record::Agent(Event::Delta {
        kind: DeltaKind::Text,
        text: text.to_owned(),
    })
}

/// Markdown view renders 400-550 ms from now. From 720 ms on the fade is over: a running fade redraws every 33 ms
/// (7 or more times in those 240 ms), while one stray redraw of the thread (it comes under Reduce Motion too) is not it.
fn late(cx: &mut VisualTestContext) -> u64 {
    crate::debug_renders::take_test_count("MarkdownOwn");
    let (mut late, mut after) = (0, 0);
    for i in 0..60 {
        frame(cx);
        let n = crate::debug_renders::take_test_count("MarkdownOwn");
        if (25..35).contains(&i) {
            late += n;
        }
        if i >= 45 {
            after += n;
        }
    }
    assert!(after <= 1, "the fade is over by 720 ms: {after} renders after it");
    late
}

/// Pushes a whole reply and returns its markdown's renders 400-550 ms after it landed (none from 720 ms on).
fn late_frames(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> u64 {
    view.update(cx, |v, cx| {
        v.push(
            &whole("A reply that came with no deltas.\n\n- one\n- two\n\nThe end."),
            cx,
        )
    });
    cx.run_until_parked();
    late(cx)
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn a_reply_that_arrives_whole_fades_in(cx: &mut TestAppContext) {
    let (_f, view, cx) = thread_with(false, cx);
    assert!(
        late_frames(&view, cx) > 0,
        "the whole reply is still fading in 400-550 ms after it landed"
    );
}

#[cfg(unix)]
#[gpui::test]
fn reduce_motion_shows_a_whole_reply_at_once(cx: &mut TestAppContext) {
    let (_f, view, cx) = thread_with(false, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert_eq!(late_frames(&view, cx), 0, "no fade under Reduce Motion");
}

#[cfg(unix)]
#[gpui::test]
fn a_later_streamed_block_fades_in_on_its_own(cx: &mut TestAppContext) {
    let (_f, view, cx) = thread_with(false, cx);
    view.update(cx, |v, cx| v.push(&delta("The first block."), cx));
    cx.run_until_parked();
    late(cx); // the first block is in
    view.update(cx, |v, cx| v.push(&delta(" It grows."), cx));
    cx.run_until_parked();
    assert_eq!(late(cx), 0, "text added to a shown block shows at once");
    view.update(cx, |v, cx| v.push(&delta("\n\nA second block."), cx));
    cx.run_until_parked();
    assert!(late(cx) > 0, "the second block fades in on its own");
}
