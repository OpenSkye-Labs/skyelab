//! #144: a new side chat says what it is and what Bring back does, in plain words; a new thread keeps its own copy.

use crate::workspace::git_menu_signin_test::node_id;
use crate::workspace::thread::composer::Submit;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};

#[gpui::test]
fn a_new_side_chat_explains_itself_and_bring_back(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    let (title, hint) = thread.read_with(cx, |t, _| t.empty_copy("demo"));
    assert_eq!(title, "New thread in demo");
    assert!(hint.starts_with("Write a prompt below."), "{hint}");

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
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    wait_until(cx, "the side chat's row", |cx| {
        side.read_with(cx, |v, _| v.thread.is_some())
    });
    let (title, hint) = side.read_with(cx, |v, _| v.empty_copy("demo"));
    assert_eq!(title, "A side chat about this thread");
    for words in [
        "without interrupting the thread",
        "same folder and account",
        "Bring back adds its last answer",
    ] {
        assert!(hint.contains(words), "{words}: {hint}");
    }
    cx.run_until_parked();
    let bring_back = node_id(cx, "side-chat-bring-back");
    // Not answered yet: it says why it waits, then what it does (#251).
    let said = bring_back.description().unwrap_or_default();
    assert!(said.ends_with(super::copy::BRING_BACK), "{said:?}");
}
