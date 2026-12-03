//! #251 item 4: before a side chat has answered, Bring back was dim plain text with nothing saying why it did
//! nothing. Disabled, it says it waits for an answer (tooltip and accessible description), and it is drawn as an
//! outlined button.

use crate::workspace::git_menu_signin_test::node_id;
use crate::workspace::thread::composer::Submit;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};

#[gpui::test]
fn a_disabled_bring_back_says_why(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update_in(cx, |t, window, cx| {
        t.prompt
            .update(cx, |p, cx| p.set_value("/side", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    cx.run_until_parked();
    let bring_back = node_id(cx, "side-chat-bring-back");
    assert_eq!(
        bring_back.disabled(),
        Some(true),
        "precondition: no answer yet"
    );
    let said = bring_back.description().unwrap_or_default();
    assert!(
        said.starts_with(super::copy::BRING_BACK_LATER),
        "DISABLED_SILENT: {said:?}"
    );
    assert!(
        said.ends_with(super::copy::BRING_BACK),
        "it still says what it does: {said:?}"
    );
}
