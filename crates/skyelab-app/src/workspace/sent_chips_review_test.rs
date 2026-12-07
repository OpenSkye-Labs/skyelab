//! #326's review: a sent message's chips and files stay with their own send.

use super::claude_folded_turns_test::one_view;
use super::thread::ThreadView;
use crate::test_wait::wait_until;
use crate::ui::image_bombs;
use gpui::TestAppContext;
use skyelab_agent::Attachment;
use skyelab_store::Store;
use std::path::Path;

/// A follow-up whose prompt row the store refuses keeps its files and chips off the store: counted while it is held,
/// its send number was the earlier same-text send's, and its files replaced that bubble's after a relaunch.
#[gpui::test]
fn a_held_send_never_lands_on_an_earlier_send(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let file = one._home.path().join("store.db");
    {
        let store = Store::open(&file).expect("store file");
        store.create_project("proj", &one.dir).expect("project");
        *one.store.lock().expect("store lock") = store; // a file, so a second connection can break its writes
    }
    let first = vec![Attachment::new("first.png", image_bombs::png(4, 4)).expect("a PNG")];
    one.view.update_in(cx, |v, window, cx| {
        let account = v.config.accounts[0].clone();
        v.launch("turn".into(), first, account, None, window, cx)
    });
    wait_until(cx, "the turn ended", |cx| {
        one.view.read_with(cx, |v, _| v.thread.is_some() && !v.working())
    });
    let id = one.view.read_with(cx, |v, _| v.thread.as_ref().expect("row").id);
    wait_until(cx, "the first send's file is stored", |_| {
        let s = one.store.lock().expect("store lock");
        !s.sent_images(id).expect("read").is_empty()
    });
    rusqlite::Connection::open(&file)
        .expect("second connection")
        .execute_batch(
            "CREATE TRIGGER fail_prompt BEFORE INSERT ON events WHEN NEW.kind IN ('prompt', 'steer')
             BEGIN SELECT RAISE(ABORT, 'injected failure'); END;",
        )
        .expect("inject failure");
    let second = vec![Attachment::new("second.png", image_bombs::png(4, 4)).expect("a PNG")];
    let sent = one.view.update(cx, |v, cx| {
        let account = v.config.accounts[0].clone();
        v.follow_up("turn".into(), second, false, &account, cx)
    });
    assert!(sent, "the follow-up went to the agent");
    wait_until(cx, "the follow-up's row is held", |cx| {
        one.view.read_with(cx, |v: &ThreadView, _| v.unsaved_events > 0)
    });
    let s = one.store.lock().expect("store lock");
    let names: Vec<(String, Option<i64>)> = (s.sent_images(id).expect("read").into_iter())
        .map(|f| (f.name, f.nth))
        .collect();
    assert_eq!(names, [("first.png".to_owned(), Some(0))], "the earlier send keeps its own file only");
    let messages = s.sent_messages(id).expect("read");
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].meta.contains("first.png"), "{messages:?}");
}
