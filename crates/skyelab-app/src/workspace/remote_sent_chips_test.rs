//! #326 on another machine's thread: a message of files alone names them, as chips, where its prompt text is empty.
//! The other machine keeps the chips; its events carry them (1.15), and a row pushed before they were kept gets them
//! from one fetch a moment later.

use super::env_harness::*;
use super::thread::ThreadView;
use super::thread_model::Item;
use super::*;
use crate::test_wait::wait_ticking;
use gpui::{TestAppContext, VisualTestContext};

fn names(cx: &mut VisualTestContext) -> Vec<String> {
    (crate::ui::test_support::tree(cx).iter())
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

/// What the other machine keeps for send `nth` of the empty text: one file, `name`.
fn keep(remote: &RemoteSide, nth: i64, name: &str) {
    let context = serde_json::json!({"kind": "Thread", "label": "Other thread", "text": "t", "thread": 5});
    let meta = serde_json::json!({"body": "", "contexts": [context], "files": [name]}).to_string();
    let message = skyelab_store::SentMessage {
        shown: String::new(),
        nth,
        meta,
    };
    let store = remote.store.lock().expect("store lock");
    store.save_sent_message(remote.thread_id, &message).expect("keep");
}

fn files_of(view: &Entity<ThreadView>, ix: usize, cx: &mut VisualTestContext) -> Option<Vec<String>> {
    view.read_with(cx, |v, _| {
        (v.sent.get(&v.items, ix)).and_then(|s| s.meta.as_ref()).map(|m| m.files.clone())
    })
}

#[gpui::test]
fn a_remote_files_only_message_names_its_files(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    remote.append(remote.thread_id, "prompt", "\"\"");
    keep(&remote, 0, "old.txt");
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    click_row(&ws, "app", cx);
    wait_ticking(cx, "remote threads", |cx| {
        sidebar(&ws, cx)[1].1 == vec!["fix the login bug".to_owned()]
    });
    click_row(&ws, "fix the login bug", cx);
    wait_ticking(cx, "the thread tab", |cx| ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 1);
    let view = ws.read_with(cx, |ws, _| ws.remote_tabs()[0].clone());
    let prompts = |view: &Entity<ThreadView>, cx: &mut VisualTestContext| -> Vec<usize> {
        view.read_with(cx, |v, _| {
            (v.items.iter().enumerate())
                .filter(|(_, i)| matches!(i, Item::Prompt(_)))
                .map(|(ix, _)| ix)
                .collect()
        })
    };
    wait_ticking(cx, "the replayed prompt's chips", |cx| {
        let p = prompts(&view, cx);
        p.len() == 1 && files_of(&view, p[0], cx).is_some()
    });
    let p = prompts(&view, cx);
    assert_eq!(files_of(&view, p[0], cx).expect("kept"), ["old.txt"]);
    let shown = names(cx);
    assert!(shown.iter().any(|n| n == "File chip: old.txt"), "NO_CHIP: {shown:?}");
    assert!(shown.iter().any(|n| n == "Prompt: old.txt"), "EMPTY: {shown:?}");
    let thread = view.read_with(cx, |v, _| {
        let meta = v.sent.get(&v.items, p[0]).and_then(|s| s.meta.clone()).expect("kept");
        meta.contexts[0].thread
    });
    assert_eq!(thread, None, "another machine's thread id never opens a thread here");

    // A live one: pushed as it is stored, before its chips are kept, as the sending machine does.
    remote.push("prompt", "\"\"");
    keep(&remote, 1, "new.txt");
    wait_ticking(cx, "the pushed prompt's chips", |cx| {
        let p = prompts(&view, cx);
        p.len() == 2 && files_of(&view, p[1], cx).is_some()
    });
    let p = prompts(&view, cx);
    assert_eq!(files_of(&view, p[1], cx).expect("fetched"), ["new.txt"]);
    assert_eq!(files_of(&view, p[0], cx).expect("kept"), ["old.txt"], "each send its own");
}
