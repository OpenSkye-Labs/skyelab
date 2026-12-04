//! QA's remote gaps on a second thread: what the right dock and the window show follows the shown remote thread, as it
//! follows the shown local one.

use super::super::changes::ChangesView;
use super::super::thread::ThreadViewEvent;
use super::changes::opened;
use super::*;

/// A second thread there in the same folder: the Changes tab opened on the first follows the shown one.
#[gpui::test]
fn the_changes_tab_follows_the_shown_remote_thread(cx: &mut TestAppContext) {
    let (remote, folder, ws, _local, first, cx) = opened(cx);
    first.update(cx, |_, cx| cx.emit(ThreadViewEvent::OpenChanges));
    let tab: Entity<ChangesView> = {
        wait_until(cx, "the Changes tab", |cx| {
            ws.read_with(cx, |ws, _| ws.changes_views.iter().any(|c| c.upgrade().is_some()))
        });
        ws.read_with(cx, |ws, _| ws.changes_views[0].upgrade().expect("tab"))
    };
    let cwd = std::fs::canonicalize(folder.path()).expect("canon");
    let second = {
        let s = remote.store.lock().expect("store");
        let row = skyelab_store::NewThread {
            project_id: remote.project_id,
            title: "the second thread",
            cwd: &cwd,
            account_id: "work",
            status: "idle",
        };
        s.create_thread(&row).expect("thread").id
    };
    let env = first.read_with(cx, |v, _| v.remote_env().cloned()).expect("machine");
    env.update(cx, |e, cx| e.load_threads(cx));
    wait_until(cx, "its row", |cx| {
        raw_sidebar(&ws, cx).into_iter().flat_map(|(_, r)| r).any(|r| r == "the second thread")
    });
    click_row(&ws, "the second thread", cx);
    wait_until(cx, "the tab follows it", |cx| {
        tab.read_with(cx, |c, _| c.remote.as_ref().is_some_and(|r| r.thread_id == second))
    });
    let shown = ws.read_with(cx, |ws, _| ws.remote_page_thread()).expect("shown");
    assert_eq!(shown.read_with(cx, |v, _| v.remote_thread_id()), Some(second));
    tab.read_with(cx, |c, _| {
        assert_eq!(c.thread.as_ref().map(|t| t.entity_id()), Some(shown.entity_id()), "it publishes for the shown one");
    });
}
