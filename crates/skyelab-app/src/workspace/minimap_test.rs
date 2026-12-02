//! The timeline minimap: a tick per prompt, the current turn's tick, and a click that jumps to its prompt.

use super::*;
use crate::workspace::thread_model::Item;

#[test]
fn ticks_spread_down_the_rail_and_the_current_one_follows_the_top_row() {
    let items = [
        Item::Prompt("one".into()),
        Item::Text("a".into()),
        Item::Prompt("two".into()),
        Item::Steer("steered".into()),
        Item::Text("b".into()),
        Item::Prompt("three".into()),
    ];
    let rows = prompt_rows(&items);
    assert_eq!(rows, [0, 2, 5], "steers fold into their turn");
    assert_eq!(tick_at(0, 3), 0.0);
    assert_eq!(tick_at(1, 3), 0.5);
    assert_eq!(tick_at(2, 3), 1.0);
    assert_eq!(current(&rows, 0), Some(0));
    assert_eq!(current(&rows, 4), Some(1), "reading turn two's reply");
    assert_eq!(current(&rows, 9), Some(2));
    assert_eq!(reply(&items, 2), Some("b"));
    assert_eq!(reply(&items, 5), None);
}

#[test]
fn a_preview_is_one_line_and_cut() {
    assert_eq!(preview("a\n\n  b\tc"), "a b c");
    let long = "x".repeat(PREVIEW + 10);
    assert_eq!(preview(&long).chars().count(), PREVIEW + 1);
}

#[test]
fn a_preview_drops_markdown_marks() {
    assert_eq!(
        reply_preview(
            "## Summary\n\nThe **four** fixes, see [docs](https://x.y) and `cfg`:\n\n- one\n- two!"
        ),
        "Summary The four fixes, see docs and cfg: one two!"
    );
    assert_eq!(
        reply_preview("fix the <Button> now"),
        "fix the now",
        "as the timeline draws it: an HTML tag shows nothing"
    );
    assert_eq!(
        preview("# not a heading *ok*"),
        "# not a heading *ok*",
        "a prompt shows as typed"
    );
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn the_rail_draws_a_tick_per_prompt_and_a_click_jumps_to_it(cx: &mut gpui::TestAppContext) {
    use crate::workspace::claude_folded_turns_test::one_view;
    let bin =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let mut items = Vec::new();
    for n in 0..3 {
        items.push(Item::Prompt(format!("prompt {n}")));
        for k in 0..30 {
            items.push(Item::Text(format!("reply {n}.{k}")));
        }
    }
    one.view.update(cx, |v, cx| {
        v.items = items.into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    for tick in ["minimap-tick-0", "minimap-tick-1", "minimap-tick-2"] {
        assert!(cx.debug_bounds(tick).is_some(), "{tick}");
    }
    assert!(cx.debug_bounds("minimap-tick-3").is_none());

    let tick = cx.debug_bounds("minimap-tick-1").expect("tick 1");
    cx.simulate_mouse_move(tick.center(), None, gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("minimap-card").is_some(),
        "hover shows the card"
    );
    let before = one
        .view
        .read_with(cx, |v, _| v.own_list().logical_scroll_top().item_ix);
    cx.simulate_click(tick.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    // The jump is animated (T3's smooth scroll), not there at once...
    let top = one
        .view
        .read_with(cx, |v, _| v.own_list().logical_scroll_top().item_ix);
    assert_ne!(
        top, 31,
        "a click doesn't jump in one frame (started at {before})"
    );
    // ...and lands on the prompt's row once it has run.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    let top = one
        .view
        .read_with(cx, |v, _| v.own_list().logical_scroll_top().item_ix);
    assert_eq!(top, 31, "prompt 1's row is at the top");
}

#[test]
fn a_long_thread_draws_a_bounded_rail_that_keeps_its_ends_and_the_current_tick() {
    use super::{MAX_TICKS, shown_ticks};
    assert_eq!(shown_ticks(5, [None, None]), vec![0, 1, 2, 3, 4]);
    let shown = shown_ticks(600, [Some(301), Some(7)]);
    assert!(shown.len() <= MAX_TICKS + 2, "{} ticks", shown.len());
    assert_eq!(
        (shown[0], shown[shown.len() - 1]),
        (0, 599),
        "first and last prompt"
    );
    assert!(
        shown.contains(&301) && shown.contains(&7),
        "current and hovered"
    );
    assert!(shown.windows(2).all(|w| w[0] < w[1]), "sorted, no repeats");
    assert_eq!(
        shown_ticks(600, [Some(900), None]).len(),
        MAX_TICKS,
        "out of range is ignored"
    );
}

/// T3's rail sits in the gutter left of the chat column: a timeline too narrow for one hides it until hovered.
#[test]
fn the_rail_shows_only_with_a_gutter() {
    use gpui::px;
    assert!(super::has_gutter(px(1000.)), "a wide timeline has room");
    assert!(!super::has_gutter(px(760.)), "the column fills it");
    assert!(!super::has_gutter(px(0.)), "not laid out yet");
}

/// #201.2: an accessibility press on a tick jumps and leaves no preview card open over the reply.
#[cfg(unix)]
#[gpui::test]
fn an_accessibility_press_jumps_and_closes_the_card(cx: &mut gpui::TestAppContext) {
    use crate::workspace::claude_folded_turns_test::one_view;
    let bin =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let mut items = Vec::new();
    for n in 0..3 {
        items.push(Item::Prompt(format!("prompt {n}")));
        for k in 0..30 {
            items.push(Item::Text(format!("reply {n}.{k}")));
        }
    }
    one.view.update(cx, |v, cx| {
        v.items = items.into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    // GPUI's fallback press hovers the tick first, as a real AXPress without our handler did.
    let tick = cx.debug_bounds("minimap-tick-1").expect("tick 1");
    cx.simulate_mouse_move(tick.center(), None, gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("minimap-card").is_some(),
        "precondition: the card is open"
    );
    cx.update(|window, cx| one.view.update(cx, |v, cx| v.press_tick(31, window, cx)));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("minimap-card").is_none(),
        "STICKY_CARD: the card stays open after the press"
    );
    let top = one
        .view
        .read_with(cx, |v, _| v.own_list().logical_scroll_top().item_ix);
    assert_eq!(top, 31, "the press jumped to prompt 1's row");
}
