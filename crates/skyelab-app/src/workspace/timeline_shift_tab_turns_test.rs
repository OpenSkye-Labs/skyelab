//! #209: Shift-Tab from the composer visits every turn's controls, the "Worked for" disclosures included, up to the
//! first turn, even when earlier turns are outside the list's drawn rows; Tab walks back down the same way.

use super::focus_rig::{four_turns, named, rig_with_threads, stop};
use gpui::TestAppContext;

fn walk(cx: &mut gpui::VisualTestContext, key: &str, until: &str) -> Vec<String> {
    let mut names = Vec::new();
    for _ in 0..80 {
        cx.simulate_keystrokes(key);
        let n = named(cx); // drawn and visible: every stop is revealed
        if n.contains(until) {
            break;
        }
        names.push(n);
    }
    names
}

#[gpui::test]
fn shift_tab_visits_every_turn_up_to_the_first(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(0, cx);
    let _view = four_turns(&r, cx);
    let names = walk(cx, "shift-tab", "Toggle tools panel");
    let pos = |want: &str| {
        names
            .iter()
            .position(|n| n.contains(want))
            .unwrap_or_else(|| panic!("Shift-Tab skipped {want:?}: {names:?}"))
    };
    let mut last = 0;
    for turn in (1..=4).rev() {
        for want in [format!("Fork from turn {turn}"), "Copy reply".into(), "Worked for".into()] {
            let at = names
                .iter()
                .enumerate()
                .skip(last)
                .find(|(_, n)| n.contains(&want))
                .map(|(i, _)| i)
                .unwrap_or_else(|| panic!("turn {turn}: no {want:?} after stop {last}: {names:?}"));
            last = at;
        }
    }
    assert!(pos("Fork from turn 1") < names.len(), "turn 1 is reached before the header");
}

#[gpui::test]
fn tab_walks_back_down_through_every_turn(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(0, cx);
    let _view = four_turns(&r, cx);
    walk(cx, "shift-tab", "Fork from turn 1");
    let names = walk(cx, "tab", "Message prompt");
    for turn in 2..=4 {
        assert!(
            names.iter().any(|n| n.contains(&format!("Fork from turn {turn}"))),
            "Tab skipped turn {turn}: {names:?}"
        );
    }
}

#[gpui::test]
fn two_shift_tabs_in_one_frame_move_two_stops(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(0, cx);
    let _view = four_turns(&r, cx);
    super::focus_rig::press_until(cx, "shift-tab", |n| n.contains("Fork from turn 3"));
    let one = walk(cx, "shift-tab", "never")[..2].to_vec(); // the two stops above, one press at a time
    super::focus_rig::press_until(cx, "tab", |n| n.contains("Fork from turn 3"));
    // Both presses before any frame draws: the second must queue behind the first's retry, not merge into it.
    cx.simulate_keystrokes("shift-tab shift-tab");
    assert_eq!(named(cx), one[1], "two quick presses, stops: {one:?}");
}

/// #220: the reporter's steps. Shift-Tab up to turn 1's "Worked for" scrolls the thread to its top, Esc goes back to
/// the composer and the Scroll to end pill shows. Shift-Tab from the composer must land on the last turn's last
/// control, below the view, not on the pill or the last turn drawn.
#[gpui::test]
fn shift_tab_from_the_composer_of_a_thread_scrolled_up_starts_at_the_last_turn(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(0, cx);
    let _view = four_turns(&r, cx);
    super::focus_rig::press_until(cx, "shift-tab", |n| n.contains("Fork from turn 1"));
    super::focus_rig::press_until(cx, "shift-tab", |n| n.contains("Worked for"));
    cx.simulate_keystrokes("escape");
    assert_eq!(named(cx), "Message prompt", "precondition: Esc goes back to the composer");
    cx.executor().advance_clock(super::timeline_list::SCROLL_TO_END_AFTER * 2);
    cx.run_until_parked();
    let pill = cx.update(|window, _| {
        crate::ui::test_support::snapshots(window).iter().any(|s| s.label() == Some("Scroll to end") && s.visible())
    });
    assert!(pill, "precondition: the thread is scrolled up, its Scroll to end pill showing");
    cx.simulate_keystrokes("shift-tab");
    let n = named(cx);
    assert!(n.contains("Fork from turn 4"), "Shift-Tab from the composer of a scrolled-up thread went to {n:?}");
}

/// Review of #224: scrolled up less than a row, the last turn sits under the composer with the pill shown.
#[gpui::test]
fn shift_tab_from_the_composer_of_a_thread_scrolled_up_a_little_starts_at_the_last_turn(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(0, cx);
    let view = four_turns(&r, cx);
    view.read_with(cx, |v, _| v.own_list().scroll_by(gpui::px(-20.)));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.executor().advance_clock(super::timeline_list::SCROLL_TO_END_AFTER * 2);
    cx.run_until_parked();
    view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.simulate_keystrokes("shift-tab");
    let n = named(cx);
    assert!(n.contains("Fork from turn 4"), "Shift-Tab went to {n:?}");
}

/// Review of #224: with no rows the climb back from the end has nowhere to go and must not swallow the key.
#[gpui::test]
fn shift_tab_from_the_composer_of_an_empty_thread_moves_the_focus(cx: &mut TestAppContext) {
    let (_r, cx) = rig_with_threads(0, cx);
    cx.dispatch_action(crate::workspace::NewThread);
    cx.run_until_parked();
    let before = cx.update(|window, cx| window.focused(cx));
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    let after = cx.update(|window, cx| window.focused(cx));
    assert!(after != before, "Shift-Tab left the focus where it was ({:?})", stop(cx).map(|s| s.name));
}
