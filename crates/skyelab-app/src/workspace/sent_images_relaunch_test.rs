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
    let shown = super::thread::composer::shown_prompt("turn", &files);
    one.view.update_in(cx, |v, window, cx| {
        let account = v.config.accounts[0].clone();
        v.launch("turn".into(), files.clone(), account, None, window, cx)
    });
    wait_until(cx, "the turn ended", |cx| {
        one.view.read_with(cx, |v, _| v.thread.is_some() && !v.working())
    });
    // A follow-up to the running agent keeps its image too.
    let more = vec![Attachment::new("second.png", image_bombs::png(4, 4)).expect("a PNG")];
    let second = super::thread::composer::shown_prompt("turn", &more);
    let sent = one.view.update(cx, |v, cx| {
        let account = v.config.accounts[0].clone();
        v.follow_up("turn".into(), more.clone(), false, &account, cx)
    });
    assert!(sent, "the follow-up went to the agent");
    wait_until(cx, "the follow-up's image is stored", |cx| {
        let id = one.view.read_with(cx, |v, _| v.thread.as_ref().map(|t| t.id)).expect("row");
        let kept = one.store.lock().expect("store lock").sent_images(id).expect("read");
        kept.iter().any(|i| i.shown == second)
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
    wait_until(cx, "the reopened thread's images", |cx| {
        reopened.read_with(cx, |v: &ThreadView, _| {
            v.sent_images.contains_key(&shown) && v.sent_images.contains_key(&second)
        })
    });
    reopened.read_with(cx, |v, _| {
        let sent = &v.sent_images[&shown];
        let names: Vec<&str> = sent.iter().map(|(n, _)| n.as_ref()).collect();
        assert_eq!(names, ["pasted-1.png", "bomb.png"], "the images only, in order");
        assert!(sent[0].1.is_ok(), "the real image draws again");
        assert!(sent[1].1.is_err(), "the bomb stays refused by the image limits");
    });
    // Deleting the thread deletes its images.
    let s = one.store.lock().expect("store lock");
    assert_eq!(s.sent_images(thread.id).expect("read").len(), 3);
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

/// Two messages with the same text each keep only their own images after a relaunch: the later one's, as in memory
/// (`keep_images` replaces), never both sets on each bubble.
#[test]
fn a_repeated_message_shows_only_the_later_images() {
    let row = |name: &str, saved_at: i64| SentImage {
        shown: "fix this\n\nAttached: x.png".into(),
        name: name.into(),
        data: image_bombs::png(4, 4),
        saved_at,
    };
    let by = super::image_viewer::from_store(vec![row("first.png", 1), row("second.png", 2)]);
    let names: Vec<&str> = by["fix this\n\nAttached: x.png"].iter().map(|(n, _)| n.as_ref()).collect();
    assert_eq!(names, ["second.png"]);
}
