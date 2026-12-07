//! Acceptance (#252): a sent image survives a relaunch. It was kept in the tab's memory only, so a reopened thread
//! showed just "Attached: pasted-1.png". Now it is stored with its thread (the store's own owner-only file), goes with
//! the thread, is bounded, and is decoded again through the image limits.

use super::claude_folded_turns_test::one_view;
use super::thread::ThreadView;
use super::*;
use crate::test_wait::wait_until;
use crate::ui::image_bombs;
use gpui::TestAppContext;
use skyelab_agent::Attachment;
use skyelab_store::{MAX_SENT_IMAGE_BYTES, SentImage, Store};
use std::path::Path;

#[gpui::test]
fn a_sent_image_shows_again_in_the_reopened_thread(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin.clone(), None);
    let files = vec![
        Attachment::new("pasted-1.png", image_bombs::png(8, 8)).expect("a PNG"),
        Attachment::new("bomb.png", image_bombs::png(100_000, 100_000)).expect("a PNG"),
        Attachment::new("notes.txt", b"hi".to_vec()).expect("text"),
    ];
    one.view.update_in(cx, |v, window, cx| {
        let account = v.config.accounts[0].clone();
        v.launch("turn".into(), files.clone(), account, None, window, cx)
    });
    wait_until(cx, "the turn ended", |cx| {
        one.view.read_with(cx, |v, _| v.thread.is_some() && !v.working())
    });
    // A follow-up to the running agent keeps its image too.
    let more = vec![Attachment::new("second.png", image_bombs::png(4, 4)).expect("a PNG")];
    let sent = one.view.update(cx, |v, cx| {
        let account = v.config.accounts[0].clone();
        v.follow_up("turn".into(), more.clone(), false, &account, cx)
    });
    assert!(sent, "the follow-up went to the agent");
    wait_until(cx, "the follow-up's image is stored", |cx| {
        let id = one.view.read_with(cx, |v, _| v.thread.as_ref().map(|t| t.id)).expect("row");
        let kept = one.store.lock().expect("store lock").sent_images(id).expect("read");
        kept.iter().any(|i| i.nth == Some(1))
    });
    let (thread, config) = one
        .view
        .read_with(cx, |v, _| (v.thread.clone().expect("thread"), v.config.clone()));
    let store = one.store.clone();
    let reopened = cx.update(|window, cx| {
        cx.new(|cx| {
            let backend = Backend {
                store,
                claude_bin: bin,
            };
            ThreadView::open(thread.clone(), config, backend, window, cx)
        })
    });
    // Both prompts read "turn": each keeps its own send's files (#326), never the later one's.
    let prompts = |v: &ThreadView| -> Vec<usize> {
        (v.items.iter().enumerate())
            .filter(|(_, i)| matches!(i, super::thread_model::Item::Prompt(t) | super::thread_model::Item::Steer(t) if t == "turn"))
            .map(|(ix, _)| ix)
            .collect()
    };
    wait_until(cx, "the reopened thread's images", |cx| {
        reopened.read_with(cx, |v: &ThreadView, _| {
            let p = prompts(v);
            p.len() == 2 && p.iter().all(|ix| v.sent.get(&v.items, *ix).is_some())
        })
    });
    reopened.read_with(cx, |v, _| {
        let p = prompts(v);
        let first = v.sent.get(&v.items, p[0]).expect("the first send");
        let names: Vec<&str> = first.images.iter().map(|(n, _)| n.as_ref()).collect();
        assert_eq!(names, ["pasted-1.png", "bomb.png"], "the images, in order");
        assert!(first.images[0].1.is_ok(), "the real image draws again");
        assert!(first.images[1].1.is_err(), "the bomb stays refused by the image limits");
        assert_eq!(first.texts, [("notes.txt".to_owned(), "hi".to_owned())], "a text file for its chip");
        let meta = first.meta.as_ref().expect("its chips");
        assert_eq!(meta.files, ["pasted-1.png", "bomb.png", "notes.txt"]);
        let second = v.sent.get(&v.items, p[1]).expect("the second send");
        let names: Vec<&str> = second.images.iter().map(|(n, _)| n.as_ref()).collect();
        assert_eq!(names, ["second.png"], "its own image only");
    });
    // Deleting the thread deletes its files.
    let s = one.store.lock().expect("store lock");
    assert_eq!(s.sent_images(thread.id).expect("read").len(), 4);
    s.set_thread_deleted(thread.id, true).expect("trash");
    s.purge_thread(thread.id).expect("purge");
    assert!(s.sent_images(thread.id).expect("read").is_empty(), "gone with the thread");
}

#[test]
fn the_store_keeps_the_newest_images_within_its_bound() {
    let store = Store::open_in_memory().expect("store");
    let project = store
        .create_project("p", Path::new("/p"))
        .expect("project");
    let thread = store
        .create_thread(&skyelab_store::NewThread {
            project_id: project.id,
            title: "t",
            cwd: Path::new("/p"),
            account_id: "a",
            status: "idle",
        })
        .expect("thread");
    let image = |n: u8| SentImage {
        shown: format!("m{n}"),
        nth: Some(0),
        name: format!("{n}.png"),
        data: vec![n; 100],
        saved_at: 0,
    };
    for n in 0..5 {
        store.save_sent_images(thread.id, &[image(n)]).expect("save");
    }
    store.trim_sent_images(250).expect("trim");
    let kept: Vec<String> = store
        .sent_images(thread.id)
        .expect("read")
        .into_iter()
        .map(|i| i.name)
        .collect();
    assert_eq!(kept, ["3.png", "4.png"], "the oldest go first");
    assert_eq!(MAX_SENT_IMAGE_BYTES, 256 << 20, "the bound the user guide names");
    store.delete_thread(thread.id).expect("delete");
    assert!(store.sent_images(thread.id).expect("read").is_empty());
}

/// Two messages sent before #326 with the same text each show only the later send's images after a relaunch (their
/// rows have no send number), never both sets on each bubble.
#[test]
fn a_repeated_old_message_shows_only_the_later_images() {
    let row = |name: &str, saved_at: i64| SentImage {
        shown: "fix this\n\nAttached: x.png".into(),
        nth: None,
        name: name.into(),
        data: image_bombs::png(4, 4),
        saved_at,
    };
    let mut sent = super::sent_message::SentMessages::default();
    sent.load(vec![row("first.png", 1), row("second.png", 2)], Vec::new());
    let items = [super::thread_model::Item::Prompt("fix this\n\nAttached: x.png".into())];
    let both = [items[0].clone(), items[0].clone()];
    for (items, ix) in [(&items[..], 0), (&both[..], 1)] {
        let got = sent.get(items, ix).expect("found by text");
        let names: Vec<&str> = got.images.iter().map(|(n, _)| n.as_ref()).collect();
        assert_eq!(names, ["second.png"]);
    }
}
