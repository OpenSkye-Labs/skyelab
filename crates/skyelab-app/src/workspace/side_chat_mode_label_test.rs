//! #211.5: a side chat always plans, so its permission chip is text, not a button with no press: a Label node named
//! "Permissions: Plan", the word "Plan" drawn beside its icon, and the tooltip saying why.

use crate::ui::test_support::snapshots;
use crate::workspace::thread::composer::Submit;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::accesskit::Role;

#[gpui::test]
fn a_side_chats_permission_chip_is_a_label_saying_plan(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update_in(cx, |t, window, cx| {
        t.prompt
            .update(cx, |p, cx| p.set_value("/side why is it slow?", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    let side = ws.read_with(cx, |ws, _| ws.side_chats[0].clone());
    let side_view = side.read_with(cx, |p, _| p.view.clone());
    wait_until(cx, "the side chat's row", |cx| {
        side_view.read_with(cx, |v, _| v.is_side_chat())
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let snaps = cx.update(|window, _| snapshots(window));
    let chips: Vec<_> = snaps
        .iter()
        .filter(|s| !s.hidden() && s.label() == Some("Permissions: Plan"))
        .map(|s| s.role())
        .collect();
    let all: Vec<_> = snaps
        .iter()
        .filter_map(|s| {
            s.label()
                .filter(|l| l.starts_with("Permissions"))
                .map(|l| (s.role(), l))
        })
        .collect();
    assert_eq!(
        chips,
        [Some(Role::Label)],
        "one chip, a Label, never a dead Button: {all:?}"
    );
    assert!(
        crate::workspace::shown_text::shown("side-mode-text")
            .first()
            .is_some_and(|(t, _)| t == "Plan"),
        "the side chat shows the word Plan"
    );
}
