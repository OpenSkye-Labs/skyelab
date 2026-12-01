//! Acceptance: while a turn runs, the timeline follows its end on a spring instead of jumping to it on every
//! new line or row; it stops following when the user scrolls up and follows again from the end; a "Scroll to end"
//! button takes a scrolled-up reader back; Reduce Motion makes every move a plain jump. Frames are stepped on the
//! test clock (docs/gpui/animation.md).

use super::thread::ThreadView;
use super::thread_model::Record;
use super::worktree_thread_test::{Fixture, fixture, hold_turn, open_thread};
use super::*;
use gpui::{
    Modifiers, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, VisualTestContext, point, px,
};
use std::time::Duration;

/// One 16 ms frame on the test clock: the frame callbacks run and the window draws. Returns how many callbacks
/// asked for it (0 once nothing moves).
pub(super) fn frame(cx: &mut VisualTestContext) -> usize {
    cx.executor().advance_clock(Duration::from_millis(16));
    let n = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    n
}

/// Frames until nothing asks for another (at most two seconds' worth).
pub(super) fn settle(cx: &mut VisualTestContext) {
    for _ in 0..120 {
        if frame(cx) == 0 {
            return;
        }
    }
    panic!("still asking for frames after 2 s");
}

/// How far the last row's bottom sits below where it rests at the list's end (0 there).
pub(super) fn below_end(view: &Entity<ThreadView>, rest: f32, cx: &mut VisualTestContext) -> f32 {
    view.read_with(cx, |v, _| {
        let list = v.own_list();
        let last = list.item_count() - 1;
        let bottom = list.bounds_for_item(last).map_or(f32::MAX, |b| f32::from(b.bottom()));
        bottom - f32::from(list.viewport_bounds().bottom()) - rest
    })
}

/// Where the last row's bottom sits against the viewport's bottom at the end (the list's own bottom padding).
pub(super) fn rest(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> f32 {
    below_end(view, 0., cx)
}

/// The first drawn row and its top on screen: what the reader sees, unlike a pixel total over rows never measured.
pub(super) fn top(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> (usize, f32) {
    view.read_with(cx, |v, _| {
        let list = v.own_list();
        let ix = list.logical_scroll_top().item_ix;
        (ix, list.bounds_for_item(ix).map_or(f32::MAX, |b| f32::from(b.top())))
    })
}

/// Where row `ix` is on screen now (`f32::MAX` once it isn't drawn).
fn now_at(view: &Entity<ThreadView>, ix: usize, cx: &mut VisualTestContext) -> f32 {
    view.read_with(cx, |v, _| v.own_list().bounds_for_item(ix).map_or(f32::MAX, |b| f32::from(b.top())))
}

/// A thread tab with enough rows to scroll and a turn held running, settled at its end with motion on.
pub(super) fn running_thread(
    cx: &mut TestAppContext,
) -> (Fixture, Entity<ThreadView>, &mut VisualTestContext) {
    thread_with(true, cx)
}

/// [`running_thread`] with no turn running when `!hold`.
pub(super) fn thread_with(
    hold: bool,
    cx: &mut TestAppContext,
) -> (Fixture, Entity<ThreadView>, &mut VisualTestContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    if hold {
        hold_turn(&f, &thread, cx);
    }
    thread.update(cx, |t, cx| {
        for n in 0..60 {
            t.push(&Record::Prompt(format!("earlier message {n}")), cx);
        }
    });
    cx.run_until_parked();
    settle(cx);
    assert_eq!(thread.read_with(cx, |t, _| t.turn_running()), hold, "the held turn runs");
    (f, thread, cx)
}

/// A tall row from the agent: twelve paragraphs.
pub(super) fn tall(n: usize) -> Record {
    Record::Agent(skyelab_agent::Event::Assistant {
        content: vec![skyelab_agent::Block::Text {
            text: (0..12).map(|l| format!("Row {n}, paragraph {l}.\n\n")).collect(),
        }],
    })
}

/// One wheel turn of `dy` pixels (positive scrolls up) over the middle of the timeline.
pub(super) fn wheel(view: &Entity<ThreadView>, dy: f32, cx: &mut VisualTestContext) {
    let position = view.read_with(cx, |v, _| v.own_list().viewport_bounds().center());
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    cx.run_until_parked();
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn a_new_row_while_a_turn_runs_glides_into_view_and_settles(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let rest = rest(&view, cx);
    view.update(cx, |v, cx| v.push(&tall(0), cx));
    cx.run_until_parked();
    let mut gaps = vec![below_end(&view, rest, cx)];
    let mut asked = 1;
    for _ in 0..60 {
        asked = frame(cx);
        gaps.push(below_end(&view, rest, cx));
        if asked == 0 {
            break;
        }
    }
    assert!(gaps[0] > 100., "the first frame jumped to the end: {gaps:?}");
    assert!(gaps.len() >= 6, "it took under 5 frames: {gaps:?}");
    for w in gaps.windows(2) {
        let (before, after) = (w[0], w[1]);
        assert!(after <= before + 0.5, "it went back down: {gaps:?}");
        assert!(after >= -1., "it overshot the end: {gaps:?}");
        if before > 8. {
            assert!(before - after <= before * 0.6, "one frame covered most of the way: {gaps:?}");
        }
    }
    assert!(gaps.last().expect("frames").abs() <= 1., "not at the end: {gaps:?}");
    assert_eq!(asked, 0, "still asking for frames at rest");
    assert!(view.read_with(cx, |v, _| v.own_list().is_following_tail()));
}

#[cfg(unix)]
#[gpui::test]
fn reduce_motion_puts_the_end_in_view_at_once(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let rest = rest(&view, cx);
    view.update(cx, |v, cx| v.push(&tall(0), cx));
    cx.run_until_parked();
    assert!(below_end(&view, rest, cx).abs() <= 1., "not at the end in the first frame");
    assert_eq!(frame(cx), 0, "a jump asks for no frames");
}

#[cfg(unix)]
#[gpui::test]
fn scrolling_up_stops_the_follow_and_the_end_resumes_it(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    view.update(cx, |v, cx| v.push(&tall(0), cx));
    cx.run_until_parked();
    frame(cx);
    wheel(&view, 300., cx); // up, mid-glide
    let (row, held) = top(&view, cx);
    settle(cx);
    assert!((now_at(&view, row, cx) - held).abs() <= 0.5, "the glide pulled the reader back down");
    view.update(cx, |v, cx| v.push(&tall(1), cx));
    cx.run_until_parked();
    settle(cx);
    let at = now_at(&view, row, cx);
    assert!((at - held).abs() <= 0.5, "a new row moved a scrolled-up reader: row {row} from {held} to {at}");

    // Back to the end, a wheel turn at a time as a hand does (one huge turn stops at the end the list measured
    // before the row just added).
    for _ in 0..40 {
        wheel(&view, -1_000., cx);
        settle(cx);
        if view.read_with(cx, |v, _| v.own_list().is_following_tail()) {
            break;
        }
    }
    let rest = rest(&view, cx);
    view.update(cx, |v, cx| v.push(&tall(2), cx));
    cx.run_until_parked();
    settle(cx);
    let (gap, following) = (below_end(&view, rest, cx), view.read_with(cx, |v, _| v.own_list().is_following_tail()));
    assert!(gap.abs() <= 1., "it doesn't follow again from the end: {gap} px off, following {following}");
}

#[cfg(unix)]
#[gpui::test]
fn scroll_to_end_shows_while_scrolled_up_and_takes_the_reader_back(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    assert!(cx.debug_bounds("scroll-to-end").is_none(), "shown at the end");
    wheel(&view, 600., cx);
    settle(cx);
    assert!(cx.debug_bounds("scroll-to-end").is_none(), "shown before T3's 150 ms");
    cx.executor().advance_clock(Duration::from_millis(110)); // about 140 ms after leaving the end
    cx.run_until_parked();
    frame(cx);
    assert!(cx.debug_bounds("scroll-to-end").is_none(), "shown before T3's 150 ms");
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    frame(cx);
    let button = cx.debug_bounds("scroll-to-end").expect("Scroll to end shows once scrolled up");
    cx.simulate_click(button.center(), Modifiers::default());
    cx.run_until_parked();
    let px_top = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| f32::from(-v.own_list().scroll_px_offset_for_scrollbar().y))
    };
    let at = px_top(cx);
    assert!(frame(cx) > 0, "the way back is a glide, not a jump");
    assert!(px_top(cx) > at, "it didn't start toward the end");
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.own_list().is_following_tail()), "not following again");
    assert!(cx.debug_bounds("scroll-to-end").is_none(), "still shown at the end");
}

/// Streamed text growing the reply a paragraph at a time glides too: no frame covers most of the way left.
#[cfg(unix)]
#[gpui::test]
fn streamed_text_growing_the_reply_glides_instead_of_jumping(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let rest = rest(&view, cx);
    let delta = |n: usize| {
        Record::Agent(skyelab_agent::Event::Delta {
            kind: skyelab_agent::DeltaKind::Text,
            text: format!("Streamed paragraph {n}, long enough to wrap onto a second line in the test window.\n\n"),
        })
    };
    let height = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let list = v.own_list();
            list.bounds_for_item(list.item_count() - 1).map_or(0., |b| f32::from(b.size.height))
        })
    };
    view.update(cx, |v, cx| v.push(&delta(0), cx));
    cx.run_until_parked();
    settle(cx);
    let start = height(cx);
    let mut gaps = Vec::new();
    for n in 1..20 {
        view.update(cx, |v, cx| v.push(&delta(n), cx));
        cx.run_until_parked();
        gaps.push(below_end(&view, rest, cx));
        for _ in 0..3 {
            frame(cx);
            gaps.push(below_end(&view, rest, cx));
        }
    }
    assert!(height(cx) > start + 100., "the deltas didn't grow the reply row");
    assert!(gaps.iter().any(|&g| g > 8.), "the reply never grew below the end: {gaps:?}");
    for w in gaps.windows(2) {
        let (before, after) = (w[0], w[1]);
        if before > 8. && after < before {
            assert!(before - after <= before * 0.6, "one frame covered most of the way: {gaps:?}");
        }
    }
    // The rest of the way once the stream stops is a glide too.
    for _ in 0..120 {
        let asked = frame(cx);
        let (before, after) = (*gaps.last().expect("frames"), below_end(&view, rest, cx));
        if before > 8. && after < before {
            assert!(before - after <= before * 0.6, "the last frames snapped: {before} to {after}");
        }
        gaps.push(after);
        if asked == 0 {
            break;
        }
    }
    assert!(below_end(&view, rest, cx).abs() <= 1., "not at the end once the stream stops");
}

#[cfg(unix)]
#[gpui::test]
fn scroll_to_end_hides_while_find_is_open(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    wheel(&view, 600., cx);
    settle(cx);
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    frame(cx);
    assert!(cx.debug_bounds("scroll-to-end").is_some(), "shown once scrolled up");
    cx.dispatch_action(super::thread_find::FindInThread);
    cx.run_until_parked();
    frame(cx);
    assert!(cx.debug_bounds("scroll-to-end").is_none(), "shown over find");
}

#[cfg(unix)]
#[gpui::test]
fn scroll_to_end_under_reduce_motion_jumps(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let rest = rest(&view, cx);
    wheel(&view, 600., cx);
    settle(cx);
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    frame(cx);
    let button = cx.debug_bounds("scroll-to-end").expect("shown once scrolled up");
    cx.simulate_click(button.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(below_end(&view, rest, cx).abs() <= 1., "not at the end in the first frame");
    assert_eq!(frame(cx), 0, "a jump asks for no frames");
}

/// A reply streamed past 2 KB is split into rows of whole blocks as it grows (`timeline::split_live`); the parts
/// take exactly the room the one row took, so a split moves nothing on screen (it took 34 px off each time: the cut
/// part lost its last gap and the next one the gap above its heading).
#[cfg(unix)]
#[gpui::test]
fn a_streamed_reply_split_into_rows_keeps_its_height(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let total = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let l = v.own_list();
            (l.item_count(), f32::from(l.max_offset_for_scrollbar().y))
        })
    };
    let first = total(cx).0;
    let mut last = total(cx);
    let mut splits = 0;
    // The fake agent's `stream` reply (fake-stream.sh): headings, list items and code blocks.
    for i in 0..450 {
        let text = if i % 100 == 0 {
            format!("\n\n## Part {}\n\n", i / 100)
        } else if i % 50 == 0 {
            "\n\n```rust\nfn tail(c: &mut Cursor) -> Field {\n    c.rest()\n}\n```\n\n".to_string()
        } else if i % 10 == 0 {
            format!("\n- step {i} keeps the tail")
        } else {
            format!(" word{i}")
        };
        view.update(cx, |v, cx| {
            v.push(
                &Record::Agent(skyelab_agent::Event::Delta {
                    kind: skyelab_agent::DeltaKind::Text,
                    text: text.clone(),
                }),
                cx,
            )
        });
        cx.run_until_parked();
        frame(cx);
        let now = total(cx);
        if now.0 != last.0 && last.0 > first {
            splits += 1;
            assert!(
                (now.1 - last.1).abs() <= 1.,
                "a split at delta {i} moved the end from {} to {}",
                last.1,
                now.1
            );
        }
        last = now;
    }
    assert!(splits >= 2, "the reply split {splits} times");
}

/// A glide costs at most one render per frame it moves (the timeline, and the thread view above it: GPUI dirties every
/// ancestor of a view that asks for a frame), and once at rest nothing renders. The row is a tall prompt: a reply
/// would also fade in (600 ms of its own redraws, `whole_reply_fade_test`).
#[cfg(unix)]
#[gpui::test]
fn a_glide_renders_once_per_frame_and_not_at_rest(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let prompt: String = (0..12).map(|l| format!("Prompt paragraph {l}.\n\n")).collect();
    view.update(cx, |v, cx| v.push(&Record::Prompt(prompt), cx));
    cx.run_until_parked();
    crate::debug_renders::take_test_count("Timeline");
    crate::debug_renders::take_test_count("ThreadView");
    let mut frames = 0;
    while frame(cx) > 0 {
        frames += 1;
        assert!(frames < 120, "never settled");
    }
    let timeline = crate::debug_renders::take_test_count("Timeline");
    let thread = crate::debug_renders::take_test_count("ThreadView");
    assert!(frames >= 4, "{frames} glide frames");
    assert!(timeline <= frames + 1, "{timeline} Timeline renders for {frames} frames");
    assert!(thread <= frames + 1, "{thread} thread view renders for {frames} frames");
    for _ in 0..10 {
        frame(cx);
    }
    assert_eq!(crate::debug_renders::take_test_count("Timeline"), 0, "renders at rest");
}
