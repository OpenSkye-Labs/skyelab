//! Own UI kit, stage 7d-2 (.agent/plans/2026-11-29-own-ui-kit-markdown-swap.md), criterion 2: in the timeline, a
//! reply drawn by ours selects as the engine's does on main. These cases run with the engine (`on = false`) and with
//! ours (`on = true`) and compare: a drag from one reply into the next, a drag that ends on a link, a press on the
//! code block's copy button, the Quote button, and a dialog opening over the selection. Auto-scroll runs on ours
//! alone (see its test).

use super::claude_folded_turns_test::{One, one_view};
use super::thread_model::Item;
use crate::ui;
use gpui::{
    ClipboardItem, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext,
    point, px,
};
use skyelab_core::Provider;
use std::path::Path;
use std::time::Duration;

const COPY: &str = if cfg!(target_os = "macos") { "cmd-c" } else { "ctrl-c" };

pub(super) fn view(cx: &mut TestAppContext, on: bool) -> (One, &mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    cx.update(|_, cx| crate::ui::markdown::engine::draw_timeline(cx, !on));
    (one, cx)
}

pub(super) fn show(one: &One, cx: &mut VisualTestContext, texts: &[String]) {
    one.view.update(cx, |v, cx| {
        v.items = texts.iter().map(|t| Item::Text(t.clone())).collect::<Vec<_>>().into();
        v.lists.reset(v.items.len());
        cx.notify();
    });
    cx.run_until_parked();
    // As in the app: the composer has the focus while the user drags over a reply.
    one.view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.run_until_parked();
}

pub(super) fn reply(cx: &mut VisualTestContext) -> gpui::Bounds<Pixels> {
    cx.debug_bounds("reply-text").expect("a reply drawn")
}

fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    for step in 1..=4 {
        let at = from + (to - from) * (step as f32 / 4.);
        cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::none());
        cx.run_until_parked();
    }
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>, count: usize) {
    for n in 1..=count {
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: n,
            first_mouse: false,
        });
        cx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: n,
        });
    }
    cx.run_until_parked();
}

pub(super) fn copied(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(String::new())));
    cx.simulate_keystrokes(COPY);
    cx.run_until_parked();
    cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

/// The selected text on whichever engine draws the timeline: since 8g-2 the facade reads ours alone, and the engine
/// (the reference) registers with gpui-base's selection.
pub(super) fn selected_text(cx: &mut VisualTestContext) -> String {
    let ours = cx.update(ui::selection::selected_text);
    match ours.is_empty() {
        true => cx.update(gpui_base::TextSelection::selected_text),
        false => ours,
    }
}

/// Clears the selection on both engines, as the facade did before 8g-2.
pub(super) fn clear(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        ui::selection::clear(window, cx);
        gpui_base::TextSelection::clear(window, cx);
    });
}

/// Runs `case` with the engine, then with ours, each in a fresh window.
fn both<T: std::fmt::Debug + PartialEq>(
    cx: &mut TestAppContext,
    case: impl Fn(&One, &mut VisualTestContext, &str) -> T,
) -> (T, T) {
    let theirs = {
        let (one, vcx) = view(cx, false);
        case(&one, vcx, "engine")
    };
    let (one, vcx) = view(cx, true);
    let ours = case(&one, vcx, "ours");
    (theirs, ours)
}

fn two_replies() -> Vec<String> {
    vec![
        "The first reply has **bold** words and a list:\n\n- one\n- two\n".into(),
        "The second reply follows it.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nAnd ends here.".into(),
    ]
}

/// Every reply row carries the same selector and `debug_bounds` keeps the last one painted, so the first reply's
/// box is read while it is the only reply; a double click there proves it is still where it was with two.
#[gpui::test]
fn a_drag_from_one_reply_into_the_next_copies_as_the_engine(cx: &mut TestAppContext) {
    let (theirs, ours) = both(cx, |one, cx, side| {
        let texts = two_replies();
        show(one, cx, &texts[..1]);
        let first = reply(cx);
        show(one, cx, &texts);
        let second = reply(cx);
        assert!(second.top() > first.bottom(), "{side}: the second reply is below the first");
        let word = first.origin + point(px(10.), px(8.));
        click(cx, word, 2);
        let clicked = copied(cx);
        assert_eq!(clicked.trim(), "The", "{side}: the first reply is where it was");
        clear(cx);
        drag(cx, first.origin + point(px(4.), px(8.)), point(second.left() + px(240.), second.top() + px(10.)));
        (copied(cx), selected_text(cx))
    });
    assert!(
        theirs.0.contains("The first reply") && theirs.0.contains("The second reply"),
        "the engine's drag crossed both replies: {:?}",
        theirs.0
    );
    assert_eq!(ours, theirs);
}

/// Forty replies of six lines each, so a press anywhere in the timeline lands on text.
pub(super) fn tall_replies() -> Vec<String> {
    (0..40)
        .map(|n| format!("Reply {n} says marker-{n} here, on a line long enough to press anywhere along it.\n\nA second line of the same reply, long enough to press on.\n\nA third line of the same reply, long enough to press on."))
        .collect()
}

/// Presses a third of the way down the timeline, holds the pointer past its top edge for `ticks` 16 ms ticks, lets
/// go, and returns the first and last markers the copy holds and whether every one between is there.
pub(super) fn hold_past_top(cx: &mut VisualTestContext, ticks: usize) -> (Option<usize>, Option<usize>, bool) {
    let r = reply(cx);
    // Wheeled back a little first, so the top reply is cut off by the timeline's edge: an edge to scroll past.
    cx.simulate_event(gpui::ScrollEvent {
        position: r.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(30.))),
        ..Default::default()
    });
    cx.run_until_parked();
    let r = reply(cx);
    let height = cx.update(|w, _| w.viewport_size().height);
    // In from the reply's left edge, clear of a reply footer's buttons (copy, time, fork).
    let from = point(r.left() + px(200.), height * 0.3);
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    // Down across a few lines, so the drag touches text wherever the press landed.
    cx.simulate_mouse_move(from + point(px(30.), px(60.)), Some(MouseButton::Left), Modifiers::none());
    cx.run_until_parked();
    let past = point(r.left() + px(40.), px(2.));
    cx.simulate_mouse_move(past, Some(MouseButton::Left), Modifiers::none());
    cx.run_until_parked();
    for _ in 0..ticks {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
    }
    cx.simulate_mouse_up(past, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let text = copied(cx);
    let held: Vec<usize> = (0..40).filter(|n| text.contains(&format!("marker-{n} "))).collect();
    let whole = held.windows(2).all(|w| w[1] == w[0] + 1);
    (held.first().copied(), held.last().copied(), whole)
}

/// Ours alone: in a test window gpui-base's drag selection doesn't survive its list scrolling under it, so it can't
/// be compared here; both follow gpui-base's rule that a selection whose end leaves the window clears.
#[gpui::test]
fn a_drag_held_past_the_top_scrolls_the_timeline(cx: &mut TestAppContext) {
    let still = {
        let (one, cx) = view(cx, true);
        show(&one, cx, &tall_replies());
        hold_past_top(cx, 0)
    };
    let (one, cx) = view(cx, true);
    show(&one, cx, &tall_replies());
    let held = hold_past_top(cx, 4);
    let (Some(top_still), Some(_), true) = still else {
        panic!("the drag without a hold selected a run of replies: {still:?}");
    };
    let (Some(top), Some(_), true) = held else {
        panic!("the held drag selected one unbroken run of replies: {held:?}");
    };
    assert!(top < top_still, "held past the top, it scrolled to earlier replies: {still:?} then {held:?}");
}

/// Held until the reply it started in scrolls out of view, the selection clears (gpui-base clears a selection whose
/// endpoint's text departs), so the copy holds nothing.
#[gpui::test]
fn a_drag_held_until_its_start_scrolls_away_clears(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(&one, cx, &tall_replies());
    assert_eq!(hold_past_top(cx, 200), (None, None, true));
}

#[gpui::test]
fn a_drag_that_ends_on_a_link_opens_nothing(cx: &mut TestAppContext) {
    let (theirs, ours) = both(cx, |one, cx, _| {
        show(one, cx, &["[the docs](https://example.com/docs) then plain words after the link".into()]);
        let r = reply(cx);
        let on_link = r.origin + point(px(10.), px(8.));
        drag(cx, point(r.left() + px(200.), on_link.y), on_link);
        let after_drag = cx.opened_url();
        (after_drag, copied(cx).is_empty())
    });
    assert_eq!(theirs, (None, false), "the engine selected without opening the link");
    assert_eq!(ours, theirs);
}

/// Ours alone since 8g-2: the copy button suppresses our selection only, so the engine's half tested the bridge.
#[gpui::test]
fn a_press_on_the_code_copy_button_starts_no_selection(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(&one, cx, &["Run:\n\n```rust\nfn main() {}\n```\n\nand then more words.".into()]);
    let button = cx.debug_bounds("code-copy").expect("a copy button on the block");
    let r = reply(cx);
    drag(cx, button.center(), r.origin + point(px(4.), px(4.)));
    assert_eq!(selected_text(cx), "", "the button press selected nothing");
}

/// Ours alone since 8g-2: the app's Quote reads our selection only, so the engine's half tested the bridge.
#[gpui::test]
fn the_quote_button_quotes_what_cmd_c_copies(cx: &mut TestAppContext) {
    let ours = {
        let (one, cx) = view(cx, true);
        let (one, side) = (&one, "ours");
        show(one, cx, &two_replies());
        let r = reply(cx);
        let y = r.top() + px(8.);
        drag(cx, point(r.left() + px(4.), y), point(r.left() + px(200.), y));
        let button = cx
            .debug_bounds("quote-selection")
            .unwrap_or_else(|| panic!("NO_QUOTE_BUTTON on {side}"));
        let text = copied(cx);
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        let chip = one.view.read_with(cx, |t, _| t.composer.contexts.first().map(|c| c.text.clone()));
        (text, chip)
    };
    assert!(!ours.0.is_empty());
    assert_eq!(ours.1.as_deref().map(str::trim), Some(ours.0.trim()), "the chip is the copy");
}

/// Ours alone since 8g-2: the dialog clears our selection only, so the engine's half tested the bridge.
#[gpui::test]
fn opening_a_dialog_clears_a_reply_selection(cx: &mut TestAppContext) {
    let ours = {
        let (one, cx) = view(cx, true);
        let one = &one;
        show(one, cx, &two_replies());
        let r = reply(cx);
        let y = r.top() + px(8.);
        drag(cx, point(r.left() + px(4.), y), point(r.left() + px(200.), y));
        let before = cx.update(ui::selection::selected_text);
        cx.update(|window, cx| {
            ui::open_dialog(window, cx, |dialog, _, _| dialog.title("Rename thread"))
        });
        cx.run_until_parked();
        (before.is_empty(), cx.update(ui::selection::selected_text), copied(cx))
    };
    assert_eq!(ours, (false, String::new(), String::new()), "the selection cleared");
}
