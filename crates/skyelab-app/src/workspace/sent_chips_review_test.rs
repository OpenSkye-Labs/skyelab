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

/// A chip send refused after its chips were taken leaves them pending; a later send of the same text without chips
/// never takes them.
#[test]
fn a_later_send_never_shows_a_refused_send_chips() {
    use super::thread::composer::composer_context::ChipKind;
    use super::thread::composer::composer_inline::marker_of;
    let mut sent = super::sent_message::SentMessages::default();
    let context = super::sent_message::SentContext {
        kind: ChipKind::Terminal,
        label: "Terminal 2".into(),
        text: "error: boom".into(),
        thread: None,
        comment: String::new(),
    };
    let body = format!("look at {}", marker_of("Terminal 2", 1));
    sent.note("look at it", &body, vec![context]); // refused: never pushed
    sent.note("look at it", "look at it", Vec::new());
    let items = [super::thread_model::Item::Prompt("look at it".into())];
    let kept = sent.keep(&items, "look at it", &[]);
    assert!(kept.message.is_none(), "STALE: {:?}", kept.message);
    assert!(sent.get(&items, 0).is_none(), "the bubble draws its text only");
}

/// A text file and an image sharing a name: the image draws as its thumbnail, the text file keeps its chip.
#[test]
fn a_file_sharing_an_image_name_keeps_its_chip() {
    let files = [
        Attachment::new("data.txt", b"rows".to_vec()).expect("text"),
        Attachment::new("data.txt", image_bombs::png(4, 4)).expect("a PNG"),
    ];
    let mut sent = super::sent_message::SentMessages::default();
    let items = [super::thread_model::Item::Prompt("see".into())];
    sent.keep(&items, "see", &files);
    let got = sent.get(&items, 0).expect("kept");
    assert_eq!(got.images.len(), 1);
    let chips: Vec<String> = (super::sent_message::chips_of(got).into_iter())
        .map(|c| c.label)
        .collect();
    assert_eq!(chips, ["data.txt"], "the text file's chip");
}

/// A message of files alone copies their names, not an empty string.
#[gpui::test]
fn a_files_only_message_copies_its_file_names(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let notes = vec![Attachment::new("notes.txt", b"hi".to_vec()).expect("text")];
    one.view.update_in(cx, |v, window, cx| {
        let account = v.config.accounts[0].clone();
        v.launch(String::new(), notes, account, None, window, cx)
    });
    wait_until(cx, "the turn ended", |cx| {
        one.view.read_with(cx, |v, _| v.thread.is_some() && !v.working())
    });
    cx.run_until_parked();
    let tree = crate::ui::test_support::tree(cx);
    let copy = (tree.iter().find(|s| s.label().is_some_and(|l| l.starts_with("Copy message"))))
        .expect("the prompt's Copy");
    assert_eq!(copy.label(), Some("Copy message: notes.txt"));
    let at = copy.bounds().center();
    cx.simulate_click(at, gpui::Modifiers::none());
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some("notes.txt"));
}
