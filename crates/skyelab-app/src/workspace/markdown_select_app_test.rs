//! Own UI kit, stage 7d-2 (.agent/plans/2026-11-29-own-ui-kit-markdown-swap.md), criterion 2: in the timeline, a
//! reply drawn by ours selects as the engine's does on main. Each case runs with the engine (`on = false`) and with
//! ours (`on = true`) and compares: a drag from one reply into the next, a drag held past the timeline's top edge
//! (auto-scroll), a drag that ends on a link, a press on the code block's copy button, the Quote button, and a dialog
//! opening over the selection.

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

fn view(cx: &mut TestAppContext, on: bool) -> (One, &mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    cx.update(|_, cx| crate::ui::markdown::engine::draw_timeline(cx, !on));
    (one, cx)
}

fn show(one: &One, cx: &mut VisualTestContext, texts: &[String]) {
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

fn reply(cx: &mut VisualTestContext) -> gpui::Bounds<Pixels> {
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

fn copied(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(String::new())));
    cx.simulate_keystrokes(COPY);
    cx.run_until_parked();
    cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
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
        cx.update(ui::selection::clear);
        drag(cx, first.origin + point(px(4.), px(8.)), point(second.left() + px(240.), second.top() + px(10.)));
        (copied(cx), cx.update(ui::selection::selected_text))
    });
    assert!(
        theirs.0.contains("The first reply") && theirs.0.contains("The second reply"),
        "the engine's drag crossed both replies: {:?}",
        theirs.0
    );
    assert_eq!(ours, theirs);
}

#[gpui::test]
fn a_drag_held_past_the_top_scrolls_the_timeline(cx: &mut TestAppContext) {
    let texts: Vec<String> = (0..40)
        .map(|n| format!("Reply number {n} says marker-{n} in a few plain words."))
        .collect();
    // Ours alone: in a test window gpui-base drops its drag selection on any wheel event, so it can't show its own
    // auto-scroll here; the live check compares it with main's.
    let (one, cx) = view(cx, true);
    let held = {
        show(&one, cx, &texts);
        let r = reply(cx);
        let from = r.origin + point(px(4.), px(8.));
        cx.simulate_mouse_move(from, None, Modifiers::none());
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(from + point(px(30.), px(0.)), Some(MouseButton::Left), Modifiers::none());
        cx.run_until_parked();
        // Wheeled back a little mid-drag, so the top reply is cut off by the timeline's edge (an edge to scroll past).
        cx.simulate_event(gpui::ScrollEvent {
            position: r.center(),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(30.))),
            ..Default::default()
        });
        cx.run_until_parked();
        // The timeline opens at its end, so the drag leaves through the top edge.
        let below = point(r.left() + px(40.), px(2.));
        for _ in 0..40 {
            cx.simulate_mouse_move(below, Some(MouseButton::Left), Modifiers::none());
            cx.executor().advance_clock(Duration::from_millis(50));
            cx.run_until_parked();
        }
        cx.simulate_mouse_up(below, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        let text = copied(cx);
        // Where the selection starts and how far it reached: the first and last markers it holds, and that it holds
        // every one between (replies scrolled out of view stay in it).
        let held: Vec<usize> = (0..40).filter(|n| text.contains(&format!("marker-{n} "))).collect();
        let whole = held.windows(2).all(|w| w[1] == w[0] + 1);
        (held.first().copied(), held.last().copied(), whole)
    };
    let (Some(reached), Some(start), true) = held else {
        panic!("the drag selected one unbroken run of replies: {held:?}");
    };
    assert!(start > 30, "it starts in the reply pressed on, at the end: {held:?}");
    assert_eq!(reached, 0, "held past the top, it scrolled to the first reply: {held:?}");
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

#[gpui::test]
fn a_press_on_the_code_copy_button_starts_no_selection(cx: &mut TestAppContext) {
    let (theirs, ours) = both(cx, |one, cx, _| {
        show(one, cx, &["Run:\n\n```rust\nfn main() {}\n```\n\nand then more words.".into()]);
        let button = cx.debug_bounds("code-copy").expect("a copy button on the block");
        let r = reply(cx);
        drag(cx, button.center(), r.origin + point(px(4.), px(4.)));
        cx.update(ui::selection::selected_text)
    });
    assert_eq!(theirs, "", "the engine's button press selected nothing");
    assert_eq!(ours, theirs);
}

#[gpui::test]
fn the_quote_button_quotes_what_cmd_c_copies(cx: &mut TestAppContext) {
    let (theirs, ours) = both(cx, |one, cx, side| {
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
    });
    assert!(!theirs.0.is_empty());
    assert_eq!(theirs.1.as_deref().map(str::trim), Some(theirs.0.trim()), "the chip is the copy");
    assert_eq!(ours, theirs);
}

#[gpui::test]
fn opening_a_dialog_clears_a_reply_selection(cx: &mut TestAppContext) {
    let (theirs, ours) = both(cx, |one, cx, _| {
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
    });
    assert_eq!(theirs, (false, String::new(), String::new()), "the engine's selection cleared");
    assert_eq!(ours, theirs);
}
