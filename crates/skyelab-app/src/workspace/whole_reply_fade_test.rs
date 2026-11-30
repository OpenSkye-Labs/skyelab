//! Acceptance (.agent/plans/2026-11-30-t3-chat-feel.md), criteria 6 and 7 (issue #117) in the app.
//! - A reply that arrives as one complete message, with no streamed deltas before it, fades in over T3's 600 ms
//!   (its blocks together, as T3's newly inserted blocks do) instead of popping in whole, then stops asking for
//!   frames. It is the only thing still asking 400-550 ms after it lands: the follow glide (~250 ms) and the row's
//!   appear fade (~100 ms) are over by then. Reduce Motion shows it at once.
//! - In a streamed reply, a block that starts after the first one has faded gets a fade of its own.

use super::thread::ThreadView;
use super::thread_model::Record;
use super::timeline_smooth_follow_test::{frame, running_thread};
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

/// Frame requests 400-550 ms from now, checking none come from 720 ms on.
fn late(cx: &mut VisualTestContext) -> usize {
    let mut late = 0;
    for i in 0..60 {
        let n = frame(cx);
        if (25..35).contains(&i) {
            late += n;
        }
        if i >= 45 {
            assert_eq!(n, 0, "the fade is over by 720 ms (frame {i})");
        }
    }
    late
}

/// Pushes a whole reply and returns how many frame requests came 400-550 ms after it landed. Every frame from
/// 720 ms on must ask for none: the fade ends.
fn late_frames(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> usize {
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
    let (_f, view, cx) = running_thread(cx);
    assert!(
        late_frames(&view, cx) > 0,
        "the whole reply is still fading in 400-550 ms after it landed"
    );
}

#[cfg(unix)]
#[gpui::test]
fn reduce_motion_shows_a_whole_reply_at_once(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert_eq!(late_frames(&view, cx), 0, "no fade under Reduce Motion");
}

#[cfg(unix)]
#[gpui::test]
fn a_later_streamed_block_fades_in_on_its_own(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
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
