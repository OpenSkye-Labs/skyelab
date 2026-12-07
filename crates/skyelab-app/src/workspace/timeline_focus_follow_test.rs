//! #190 under a running turn: Tab between controls already in view never moves a timeline that follows its end; Tab
//! onto one out of view reveals it through the list (never a wheel), stops following as a scroll there would, and the
//! Scroll to end pill offers the way back.

use super::thread_model::Record;
use super::timeline_focus_reveal_test::{
    bounds_of, focused, rooted_thread, seen_rect, shown, tab_to, table_reply,
};
use super::timeline_smooth_follow_test::{settle, top};
use gpui::TestAppContext;
use std::time::Duration;

#[cfg(unix)]
#[gpui::test]
fn tab_between_controls_in_view_keeps_following(cx: &mut TestAppContext) {
    let (_f, view, cx) = rooted_thread(true, cx);
    view.update(cx, |v, cx| v.push(&table_reply(0), cx));
    cx.run_until_parked();
    settle(cx);
    // From the composer back, as the timeline's end is entered (Tab from above starts at its first row).
    tab_to(cx, "Copy table", true);
    settle(cx);
    let rect = seen_rect(&view, cx);
    // The code block after the table: its header's Wrap lines comes before its Copy (#333).
    for label in ["Copy table", "Wrap lines"] {
        let at = bounds_of(cx, label).expect("drawn");
        assert!(shown(at, rect), "precondition: {label} {at:?} is in view");
    }
    let before = top(&view, cx);
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    settle(cx);
    assert_eq!(focused(cx).as_deref(), Some("Wrap lines"));
    let after = top(&view, cx);
    assert!(
        after.0 == before.0 && (after.1 - before.1).abs() <= 0.5,
        "the reader moved: {before:?} -> {after:?}"
    );
    assert!(view.read_with(cx, |v, _| v.own_list().is_following_tail()), "it stopped following");
    // A new streamed row still glides the end in.
    view.update(cx, |v, cx| v.push(&Record::Prompt("more".into()), cx));
    cx.run_until_parked();
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.own_list().is_following_tail()), "it stopped following after a row");
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert!(cx.debug_bounds("scroll-to-end").is_none(), "Scroll to end shows at the end");
}

#[cfg(unix)]
#[gpui::test]
fn tab_onto_a_control_out_of_view_reveals_it_and_stops_following(cx: &mut TestAppContext) {
    let (_f, view, cx) = rooted_thread(true, cx);
    // The last row: a reply taller than the timeline, so at the end its table sits above the view.
    view.update(cx, |v, cx| v.push(&table_reply(40), cx));
    cx.run_until_parked();
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.own_list().is_following_tail()), "precondition: following");
    let rect = seen_rect(&view, cx);
    let at = bounds_of(cx, "Copy table").expect("the reply's row is drawn");
    assert!(at.bottom() < rect.top(), "precondition: Copy table {at:?} starts above the view");
    tab_to(cx, "Copy table", false);
    settle(cx);
    let at = bounds_of(cx, "Copy table").expect("drawn");
    assert!(shown(at, seen_rect(&view, cx)), "Copy table {at:?} is not in view");
    assert!(!view.read_with(cx, |v, _| v.own_list().is_following_tail()), "it still follows the end");
    // It stays put while the turn streams on, and the pill offers the way back.
    let held = top(&view, cx);
    view.update(cx, |v, cx| v.push(&Record::Prompt("more".into()), cx));
    cx.run_until_parked();
    settle(cx);
    let now = top(&view, cx);
    assert!(
        now.0 == held.0 && (now.1 - held.1).abs() <= 0.5,
        "a new row pulled the reader away: {held:?} -> {now:?}"
    );
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert!(cx.debug_bounds("scroll-to-end").is_some(), "no Scroll to end pill");
}

/// The reporter's streaming case: a reply streams in taller than the timeline, following the end. It has no controls
/// yet and the replies above it aren't drawn (a GPUI list paints only the rows in view), so Shift-Tab from the
/// composer went past the whole timeline to the header. It now lands on the last control above, revealed, the list
/// stops following and the Scroll to end pill shows.
#[cfg(unix)]
#[gpui::test]
fn shift_tab_from_the_composer_enters_a_streaming_timeline(cx: &mut TestAppContext) {
    use skyelab_agent::{DeltaKind, Event};
    let (_f, view, cx) = rooted_thread(true, cx);
    view.update(cx, |v, cx| v.push(&table_reply(0), cx));
    view.update(cx, |v, cx| v.push(&Record::Prompt("go on".into()), cx));
    let long: String = (0..80)
        .map(|p| format!("Streaming paragraph {p}, which goes on for a while.\n\n"))
        .collect();
    view.update(cx, |v, cx| {
        v.push(&Record::Agent(Event::Delta { kind: DeltaKind::Text, text: long }), cx)
    });
    cx.run_until_parked();
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.own_list().is_following_tail()), "precondition: following");
    assert!(bounds_of(cx, "Copy code").is_none(), "precondition: the earlier reply isn't drawn");
    tab_to(cx, "Message prompt", false);
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    settle(cx);
    let label = focused(cx).expect("something has the focus");
    let at = bounds_of(cx, &label).expect("drawn");
    let in_reply = view.read_with(cx, |v, _| {
        let list = v.own_list();
        (0..list.item_count()).filter_map(|ix| list.bounds_for_item(ix)).any(|b| b.contains(&at.center()))
    });
    assert!(in_reply, "Shift-Tab went to {label:?}, outside the timeline's rows");
    assert!(shown(at, seen_rect(&view, cx)), "{label} {at:?} is not in view");
    assert!(!view.read_with(cx, |v, _| v.own_list().is_following_tail()), "it still follows the end");
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert!(cx.debug_bounds("scroll-to-end").is_some(), "no Scroll to end pill");
}
