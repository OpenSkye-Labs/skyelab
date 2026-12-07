//! #348 on another machine's thread: a pushed prompt's chips are fetched whatever that machine's clock says, and a
//! fetch the connection dropped is made again once it is back.

use super::env_harness::*;
use super::thread::ThreadView;
use super::thread_model::Item;
use super::*;
use crate::test_wait::wait_ticking;
use gpui::{TestAppContext, VisualTestContext};

/// What the other machine keeps for send `nth` of the empty text: one file, `name`.
fn keep(remote: &RemoteSide, nth: i64, name: &str) {
    let meta = serde_json::json!({"body": "", "files": [name]}).to_string();
    let message = skyelab_store::SentMessage {
        shown: String::new(),
        nth,
        meta,
    };
    let store = remote.store.lock().expect("store lock");
    store.save_sent_message(remote.thread_id, &message).expect("keep");
}

fn open(ws: &Entity<Workspace>, remote: &RemoteSide, cx: &mut VisualTestContext) -> Entity<ThreadView> {
    connect(ws, remote, cx);
    click_row(ws, "app", cx);
    wait_ticking(cx, "remote threads", |cx| {
        sidebar(ws, cx)[1].1 == vec!["fix the login bug".to_owned()]
    });
    click_row(ws, "fix the login bug", cx);
    wait_ticking(cx, "the thread tab", |cx| ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 1);
    ws.read_with(cx, |ws, _| ws.remote_tabs()[0].clone())
}

/// The first prompt row's file names, once it has chips.
fn files(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> Option<Vec<String>> {
    view.read_with(cx, |v, _| {
        let ix = v.items.iter().position(|i| matches!(i, Item::Prompt(_)))?;
        (v.sent.get(&v.items, ix)).and_then(|s| s.meta.as_ref()).map(|m| m.files.clone())
    })
}

fn has_prompt(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |v, _| v.items.iter().any(|i| matches!(i, Item::Prompt(_))))
}

/// The sending machine's clock is an hour behind: its live prompt looks old by time, yet it was pushed, so its chips
/// are fetched.
#[gpui::test]
fn a_pushed_prompt_from_a_machine_whose_clock_is_behind_gets_its_chips(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    let view = open(&ws, &remote, cx);
    let mut event = remote.append(remote.thread_id, "prompt", "\"\"");
    event.created_at = crate::ui::now_ms() - 3_600_000;
    remote.daemon.as_ref().expect("served").push_event(event);
    keep(&remote, 0, "new.txt");
    wait_ticking(cx, "the pushed prompt", |cx| has_prompt(&view, cx));
    wait_ticking(cx, "SKEW: the pushed prompt's chips", |cx| files(&view, cx).is_some());
    assert_eq!(files(&view, cx).expect("fetched"), ["new.txt"]);
}

/// The connection drops before the one fetch: once it is back, the fetch is made again.
#[gpui::test]
fn a_fetch_the_connection_dropped_is_made_again_after_reconnect(cx: &mut TestAppContext) {
    let mut remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    let view = open(&ws, &remote, cx);
    remote.push("prompt", "\"\"");
    wait_until(cx, "the pushed prompt", |cx| has_prompt(&view, cx));
    remote.stop();
    wait_until(cx, "reconnecting", |cx| state(&ws, cx).starts_with("Reconnecting"));
    keep(&remote, 0, "late.txt");
    // Past the fetch's moment: it ran while the connection was down.
    for _ in 0..30 {
        if let Some(d) = cx.executor().dispatcher().as_test() {
            d.scheduler().clock().advance(std::time::Duration::from_millis(100));
        }
        cx.run_until_parked();
    }
    assert!(files(&view, cx).is_none(), "nothing could be fetched yet");
    remote.serve();
    wait_ticking(cx, "RETRY: the chips after the reconnect", |cx| files(&view, cx).is_some());
    assert_eq!(files(&view, cx).expect("fetched"), ["late.txt"]);
}
