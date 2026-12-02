//! #180: every close of the floating tools panel (Esc, the toggle, a click on the backdrop) slides it out over the
//! page on the dock's close spring, with the backdrop fading, and then hands the keys back. The backdrop's close used
//! to skip the spring, and the toggle's collapsed the panel inline, so the thread reflowed under it.

use super::layout::ToggleRightPanel;
use super::worktree_thread_test::{fixture, open_thread_with};
use super::*;
use crate::ui::dock::DockPlacement;
use gpui::{Entity, VisualTestContext, px, size};
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
enum Close {
    Escape,
    Toggle,
    Backdrop,
}

fn frames(cx: &mut VisualTestContext) -> usize {
    let n = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    n
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..80 {
        cx.executor().advance_clock(Duration::from_millis(16));
        if frames(cx) == 0 {
            return;
        }
    }
    panic!("the motion never settled");
}

/// The tools panel floating at 900 pt, opened from the composer, settled.
fn floating<'a>(
    f: &worktree_thread_test::Fixture,
    cx: &'a mut gpui::TestAppContext,
) -> (Entity<Workspace>, Entity<thread::ThreadView>, &'a mut VisualTestContext) {
    let (ws, thread, cx) = open_thread_with(f, true, cx);
    cx.update(|window, cx| {
        window.activate_window();
        cx.set_reduce_motion(false);
    });
    cx.simulate_resize(size(px(900.), px(800.)));
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    if !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
    }
    cx.run_until_parked();
    settle(cx);
    assert!(
        ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()),
        "precondition: the panel floats at 900 pt"
    );
    (ws, thread, cx)
}

fn close_slides_over_the_page(close: Close, cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = floating(&f, cx);
    let page = cx.debug_bounds("dock-overlay-backdrop").expect("the backdrop over the page");
    match close {
        Close::Escape => cx.simulate_keystrokes("escape"),
        Close::Toggle => cx.dispatch_action(ToggleRightPanel),
        Close::Backdrop => cx.simulate_click(page.origin + gpui::point(px(20.), px(300.)), gpui::Modifiers::none()),
    }
    cx.run_until_parked();
    assert!(
        !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)),
        "{close:?} closed the panel"
    );
    cx.executor().advance_clock(Duration::from_millis(50));
    frames(cx);
    frames(cx);
    let backdrop = cx.debug_bounds("dock-overlay-backdrop");
    assert_eq!(
        backdrop.map(|b| b.size.width),
        Some(page.size.width),
        "{close:?}: mid-close the panel still slides out over the whole page (no inline collapse, no reflow)"
    );
    let closing: &'static str = format!("dock-closing-{}", DockPlacement::Right as u8).leak();
    assert!(cx.debug_bounds(closing).is_some(), "{close:?}: the close spring runs");
    settle(cx);
    assert!(cx.debug_bounds("dock-overlay-backdrop").is_none(), "{close:?}: gone once settled");
    let back = thread.read_with(cx, |t, cx| t.prompt.read(cx).focus_handle(cx).clone());
    assert!(
        cx.update(|window, _| back.is_focused(window)),
        "{close:?}: the keys went back to the composer"
    );
}

#[gpui::test]
fn escape_slides_the_sheet_out(cx: &mut gpui::TestAppContext) {
    close_slides_over_the_page(Close::Escape, cx);
}

#[gpui::test]
fn the_toggle_slides_the_sheet_out(cx: &mut gpui::TestAppContext) {
    close_slides_over_the_page(Close::Toggle, cx);
}

#[gpui::test]
fn the_backdrop_slides_the_sheet_out(cx: &mut gpui::TestAppContext) {
    close_slides_over_the_page(Close::Backdrop, cx);
}

/// #222: the window narrowed while the keys were in the inline side chat's prompt, so the sheet had no focus to hand
/// back; Esc closed it onto the workspace root, which has no accessibility node (the OS reported the window).
#[cfg(unix)] // the side chat's agent is the fake shell script
#[gpui::test]
fn esc_in_a_side_chat_narrowed_into_a_sheet_lands_on_the_composer(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread_with(&f, true, cx);
    cx.update(|window, cx| {
        window.activate_window();
        cx.set_reduce_motion(false);
    });
    super::side_chat::follow_test::with_side_chat(&ws, &thread, cx);
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    settle(cx);
    cx.simulate_resize(size(px(900.), px(800.)));
    // The window's bounds observer refits on a real resize; the test platform's needs the call (as `focus_rig`).
    ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
    settle(cx);
    assert!(ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "precondition: the panel floats");
    let in_side = side.update_in(cx, |t, window, cx| t.prompt.read(cx).focus_handle(cx).is_focused(window));
    assert!(in_side, "precondition: the keys stay in the side chat's prompt");
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(!ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)), "Esc closed the sheet");
    let in_composer = thread.update_in(cx, |t, window, cx| t.prompt.read(cx).focus_handle(cx).is_focused(window));
    assert!(in_composer, "the focus didn't land on the thread's composer");
}

/// #225 (an escape of #222): the side chat had a reply, then Esc closed the 900 pt sheet onto nothing and every key,
/// ⌘K included, went dead until a click. The reporter's three paths: the reply sent inline before narrowing, sent in a
/// sheet the window narrowed into, and sent in a sheet opened with the toggle (⌥⌘R) at 900 pt.
#[cfg(unix)] // the side chat's agent is the fake shell script
fn esc_after_a_side_chat_reply(path: ReplyPath, cx: &mut gpui::TestAppContext) {
    use super::worktree_thread_test::{send, wait_until};
    let f = fixture();
    let (ws, thread, cx) = open_thread_with(&f, true, cx);
    cx.update(|window, cx| {
        window.activate_window();
        cx.set_reduce_motion(false);
    });
    super::side_chat::follow_test::with_side_chat(&ws, &thread, cx);
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    let reply = |cx: &mut VisualTestContext| {
        side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
        send(cx);
        wait_until(cx, "the side chat's reply", |cx| {
            side.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
        });
        settle(cx);
    };
    if path == ReplyPath::Inline {
        reply(cx);
    }
    if path == ReplyPath::Toggled {
        cx.dispatch_action(ToggleRightPanel);
        settle(cx);
        thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    } else {
        side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    }
    settle(cx);
    cx.simulate_resize(size(px(900.), px(800.)));
    ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
    settle(cx);
    if path == ReplyPath::Toggled {
        cx.dispatch_action(ToggleRightPanel);
        settle(cx);
    }
    assert!(ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "{path:?}: precondition: the panel floats");
    if path != ReplyPath::Inline {
        reply(cx);
    }
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(
        !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)),
        "{path:?}: Esc closed the sheet"
    );
    let in_composer = thread.update_in(cx, |t, window, cx| t.prompt.read(cx).focus_handle(cx).is_focused(window));
    let focused = cx.update(|window, cx| window.focused(cx).map(|h| format!("{h:?}")));
    assert!(in_composer, "{path:?}: the focus didn't land on the thread's composer: {focused:?}");
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ReplyPath {
    Inline,
    Narrowed,
    Toggled,
}

#[cfg(unix)]
#[gpui::test]
fn esc_after_a_side_chat_reply_inline(cx: &mut gpui::TestAppContext) {
    esc_after_a_side_chat_reply(ReplyPath::Inline, cx);
}

#[cfg(unix)]
#[gpui::test]
fn esc_after_a_side_chat_reply_in_a_narrowed_sheet(cx: &mut gpui::TestAppContext) {
    esc_after_a_side_chat_reply(ReplyPath::Narrowed, cx);
}

#[cfg(unix)]
#[gpui::test]
fn esc_after_a_side_chat_reply_in_a_toggled_sheet(cx: &mut gpui::TestAppContext) {
    esc_after_a_side_chat_reply(ReplyPath::Toggled, cx);
}
