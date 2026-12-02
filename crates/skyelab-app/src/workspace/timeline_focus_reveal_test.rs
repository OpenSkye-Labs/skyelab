//! #190 at the reporter's case: Tab onto a reply's "Copy table" button scrolled out of the timeline brings it into
//! view, clear of the top fade and the floating composer.

use super::thread::ThreadView;
use super::thread_model::Record;
use super::timeline_smooth_follow_test::settle;
use super::worktree_thread_test::{Fixture, fixture, hold_turn, open_thread_with};
use gpui::{Bounds, Entity, ListOffset, Pixels, TestAppContext, VisualTestContext, px};
use skyelab_agent::{Block, Event};

/// A reply with a table, then a code block, then `paragraphs` paragraphs (40 make it taller than the timeline).
pub(super) fn table_reply(paragraphs: usize) -> Record {
    let mut text = String::from(
        "Here is the summary.\n\n| name | count |\n|---|---|\n| alpha | 1 |\n| beta | 2 |\n\n```\nlet x = 1;\n```\n\n",
    );
    for p in 0..paragraphs {
        text.push_str(&format!("Paragraph {p} of the long reply, which goes on for a while.\n\n"));
    }
    Record::Agent(Event::Assistant {
        content: vec![Block::Text { text }],
    })
}

/// The label of the focused observed control, if any. A node whose focus binding wasn't observed (the sidebar's
/// hover buttons) panics when asked; it is skipped.
pub(super) fn focused(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.focused())).ok().flatten()
                == Some(true)
        })
        .and_then(|s| s.label().map(str::to_owned))
}

/// Where the observed control named `label` was drawn.
pub(super) fn bounds_of(cx: &mut VisualTestContext, label: &str) -> Option<Bounds<Pixels>> {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label))
        .map(|s| s.bounds())
}

/// Presses Tab (or Shift-Tab) until `label` has the focus, at most 400 times.
pub(super) fn tab_to(cx: &mut VisualTestContext, label: &str, back: bool) {
    for _ in 0..400 {
        if focused(cx).as_deref() == Some(label) {
            return;
        }
        cx.simulate_keystrokes(if back { "shift-tab" } else { "tab" });
        cx.run_until_parked();
    }
    panic!("Tab never reached {label}");
}

/// The part of the timeline a reader sees: under the top fade, above the floating composer stack.
pub(super) fn seen_rect(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let (wid, rem) = cx.update(|window, _| (window.window_handle().window_id(), window.rem_size()));
    view.read_with(cx, |v, _| {
        let list = v.own_list().viewport_bounds();
        let cover = super::floating_stack::inset(&v.details.stack_heights, wid);
        Bounds::from_corners(
            gpui::point(list.left(), list.top() + rem * 1.5),
            gpui::point(list.right(), list.bottom() - cover),
        )
    })
}

/// Scrolls the list as a reader would leave it: a new top and a redraw (the timeline is a cached view).
fn scroll_list(view: &Entity<ThreadView>, to: ListOffset, cx: &mut VisualTestContext) {
    view.read_with(cx, |v, _| v.own_list().scroll_to(to));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    settle(cx);
}

pub(super) fn shown(b: Bounds<Pixels>, rect: Bounds<Pixels>) -> bool {
    b.top() >= rect.top() - px(0.5) && b.bottom() <= rect.bottom() + px(0.5)
}

/// A thread tab in a window drawn as the app draws it (the kit's root, which owns Tab and the focus record), with
/// enough rows to scroll, a turn held running when `hold`, settled at its end with motion on.
pub(super) fn rooted_thread(
    hold: bool,
    cx: &mut TestAppContext,
) -> (Fixture, Entity<ThreadView>, &mut VisualTestContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx);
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
    (f, thread, cx)
}

/// A thread with a long table reply and 30 rows after it, scrolled so the reply's table is above the view.
fn scrolled_past_the_table(
    cx: &mut TestAppContext,
) -> (Fixture, Entity<ThreadView>, &mut VisualTestContext, usize) {
    let (f, view, cx) = rooted_thread(false, cx);
    let ix = view.update(cx, |v, cx| {
        v.push(&table_reply(40), cx);
        // Rows after it, so it can be scrolled wholly away above the view.
        for n in 0..30 {
            v.push(&Record::Prompt(format!("later message {n}")), cx);
        }
        v.own_list().item_count() - 31
    });
    cx.run_until_parked();
    settle(cx);
    // Down into the reply, past its table.
    scroll_list(
        &view,
        ListOffset {
            item_ix: ix,
            offset_in_item: px(600.),
        },
        cx,
    );
    (f, view, cx, ix)
}

#[cfg(unix)]
#[gpui::test]
fn tab_onto_a_copy_table_button_scrolled_away_brings_it_into_view(cx: &mut TestAppContext) {
    let (_f, view, cx, _) = scrolled_past_the_table(cx);
    let rect = seen_rect(&view, cx);
    let before = bounds_of(cx, "Copy table").expect("the reply's row is drawn");
    assert!(before.bottom() < rect.top(), "precondition: Copy table starts above the view");
    tab_to(cx, "Copy table", true);
    settle(cx);
    let after = bounds_of(cx, "Copy table").expect("drawn");
    assert!(shown(after, seen_rect(&view, cx)), "Copy table {after:?} is not in the seen part {rect:?}");
}

#[cfg(unix)]
#[gpui::test]
fn a_control_under_the_composer_is_lifted_above_it(cx: &mut TestAppContext) {
    let (_f, view, cx, _) = scrolled_past_the_table(cx);
    tab_to(cx, "Copy code", false);
    settle(cx);
    // Put Copy code under the floating composer (inside the list, below the seen part)...
    let rect = seen_rect(&view, cx);
    let at = bounds_of(cx, "Copy code").expect("drawn");
    let under = rect.bottom() + px(10.);
    view.read_with(cx, |v, _| v.own_list().scroll_by(at.bottom() - under));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    settle(cx);
    let at = bounds_of(cx, "Copy code").expect("drawn");
    let list = view.read_with(cx, |v, _| v.own_list().viewport_bounds());
    assert!(
        at.bottom() > rect.bottom() && at.top() < list.bottom(),
        "precondition: Copy code {at:?} sits under the composer (seen part ends at {})",
        rect.bottom()
    );
    // ...then Shift-Tab away and Tab back onto it.
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    settle(cx);
    tab_to(cx, "Copy code", false);
    settle(cx);
    let at = bounds_of(cx, "Copy code").expect("drawn");
    assert!(shown(at, seen_rect(&view, cx)), "Copy code {at:?} stays under the composer");
}

/// A row scrolled wholly away keeps a focused control in it (#194): GPUI keeps drawing the row through its
/// `FocusableRows` handle, after the visible ones at a made-up spot, so the focus stays and no reveal starts from that
/// spot (it would scroll the wrong way): the list stays where the user scrolled it.
#[cfg(unix)]
#[gpui::test]
fn a_control_in_a_row_scrolled_wholly_away_keeps_the_focus(cx: &mut TestAppContext) {
    let (_f, view, cx, ix) = scrolled_past_the_table(cx);
    tab_to(cx, "Copy table", false);
    settle(cx);
    let away = ListOffset {
        item_ix: ix + 10,
        offset_in_item: px(0.),
    };
    scroll_list(&view, away, cx);
    settle(cx);
    let stop = cx.update(|window, cx| crate::ui::test_support::focused_stop(window, cx));
    assert!(
        stop.is_some_and(|s| s.name.starts_with("Copy table")),
        "the focus left the row scrolled away"
    );
    let top = view.read_with(cx, |v, _| v.own_list().logical_scroll_top());
    assert_eq!(top.item_ix, away.item_ix, "the list jumped back to the focused row");
}
