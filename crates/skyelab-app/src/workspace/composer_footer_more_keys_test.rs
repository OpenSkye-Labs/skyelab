//! Review of #252: Switch machine in the footer's "…" menu, chosen with the keyboard, opened the machine menu at the
//! window's top-left corner (a keyboard click has no position). It now opens unanchored, as the palette's does.

use super::composer_footer_overflow_test::{docks, redraw};
use super::env_harness::FakeTailnet;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::{Modifiers, px, size};
use std::sync::Arc;

#[gpui::test]
fn the_overflows_switch_machine_opens_the_menu_by_keyboard(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.set_environments(
            Arc::new(FakeTailnet::default()),
            None,
            skyelab_client::Options::default(),
            window,
            cx,
        )
    });
    send(cx);
    wait_until(cx, "the thread", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some())
    });
    super::side_chat_account_cut_test::with_meter(&thread, cx);
    docks(&ws, true, true, cx);
    cx.simulate_resize(size(px(1100.), px(800.)));
    redraw(&thread, cx);
    let id = thread.entity_id();
    let more = cx
        .debug_bounds(Box::leak(format!("footer-more-{id}").into_boxed_str()))
        .expect("precondition: the machine is in the footer's \"…\" at 1100 pt");
    cx.simulate_click(more.center(), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    let picker = ws.read_with(cx, |ws, _| ws.env_picker().expect("picker"));
    let (open, anchor) = picker.read_with(cx, |p, _| (p.open, p.anchor));
    assert!(open, "the keyboard's Switch machine opens the machine menu");
    assert_eq!(anchor, None, "CORNER: a keyboard press has no point, so the menu opens unanchored");
}
