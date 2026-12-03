//! Acceptance (#236, an escape of #233): with the context meter drawn, every composer's account chip shows its whole
//! name, the docked side chat's included; the meter shortens first ("12%"), and keeps its word where there is room.

use super::side_chat::SideAsk;
use super::thread::ThreadViewEvent;
use super::worktree_thread_test::{fixture_named, open_thread, send, wait_until};
use crate::ui::dock::DockPlacement;
use crate::ui::shown_text;
use gpui::{px, size};

const ACCOUNT: &str = "Claude (work)";

#[gpui::test]
fn the_account_stays_whole_beside_the_context_meter(cx: &mut gpui::TestAppContext) {
    let mut f = fixture_named("orbit-planner");
    f.config.accounts[0].label = ACCOUNT.into();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update(cx, |_, cx| cx.emit(ThreadViewEvent::Side(SideAsk::New(None))));
    wait_until(cx, "the side chat", |cx| ws.read_with(cx, |ws, _| ws.side_chats.len() == 1));
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    // What real Claude reports after a turn: 12% of 200k.
    for view in [&thread, &side] {
        view.update(cx, |v, cx| {
            v.context.tokens = Some(24_000);
            v.context.windows = vec![(None, 200_000)];
            cx.notify();
        });
    }
    let (main_id, side_id) = (thread.entity_id(), side.entity_id());
    let mut found = Vec::new();
    for w in [1940., 1100., 900.] {
        cx.simulate_resize(size(px(w), px(1000.)));
        cx.run_until_parked();
        // As the app's window-bounds observer does: a narrow window hides the sidebar for the panel.
        ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
        super::side_chat_account_cut_test::resize_dock(&ws, px(291.), cx);
        ws.update_in(cx, |ws, window, cx| {
            let id = ws.side_chats[0].entity_id().into();
            if !ws.dock.read(cx).is_dock_open(DockPlacement::Right) {
                ws.toggle(DockPlacement::Right, window, cx);
            }
            ws.dock.update(cx, |d, cx| d.select_panel(id, window, cx));
        });
        // Twice: the footer's choice reads the row's width from the frame before.
        for _ in 0..2 {
            shown_text::clear();
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
        let side_meter = shown_text::shown(&format!("footer-context-text-{side_id}"));
        assert!(!side_meter.is_empty(), "precondition: the side chat draws its meter at {w} pt");
        let main_meter = shown_text::shown(&format!("footer-context-text-{main_id}"));
        assert!(!main_meter.is_empty(), "precondition: the thread draws its meter at {w} pt");
        if w == 1940. && main_meter.iter().any(|(t, _)| t != "12% context") {
            found.push(format!("{w} pt: the main composer's meter drew {main_meter:?}, want \"12% context\""));
        }
        // Sidebar rows draw the same badge, and a row may cut it to a readable start (#184's rule; with the project
        // left out of rows that all share it, #262, the row has room for one): the two composers draw it whole.
        let drawn = shown_text::shown(&format!("account-name:{ACCOUNT}"));
        let whole = drawn.iter().filter(|(text, _)| text == ACCOUNT).count();
        if whole < 2 {
            found.push(format!(
                "{w} pt: {whole} whole account chips of {drawn:?} (meter {side_meter:?}), want the thread's and the side chat's"
            ));
        }
    }
    assert!(found.is_empty(), "CUT:\n{}", found.join("\n"));
}
