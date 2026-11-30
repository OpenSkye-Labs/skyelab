//! #78: the composer footer's branch chip shows the whole branch when the footer has room, and when it doesn't (a
//! side chat in the tools panel) it cuts the start, so the end of the name (the part that differs) stays.

use super::changes_names_fit_test::shown_fitting;
use super::shown_text;
use super::side_chat::SideAsk;
use super::thread::ThreadViewEvent;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::{px, size};

const BRANCH: &str = "feature/a-long-shared-prefix/name-two";

#[gpui::test]
fn the_branch_chip_keeps_the_end_of_the_name(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let ok = std::process::Command::new("git")
        .args(["checkout", "-q", "-b", BRANCH])
        .current_dir(&f.project)
        .env_remove("GIT_DIR")
        .status()
        .expect("git")
        .success();
    assert!(ok, "git checkout -b");
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    send(cx);
    wait_until(cx, "the turn ends and the footer reads the branch", |cx| {
        thread.read_with(cx, |t, _| {
            t.thread.is_some() && !t.turn_running() && t.composer.footer.branch.is_some()
        })
    });
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let main = format!("footer-branch-{}", thread.entity_id());
    assert_eq!(
        shown_fitting(cx, &main),
        BRANCH,
        "BRANCH_CUT_WITH_ROOM: the thread page's footer has room for the whole name"
    );

    thread.update(cx, |_, cx| {
        cx.emit(ThreadViewEvent::Side(SideAsk::New(None)))
    });
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    cx.run_until_parked();
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let side = ws
        .read_with(cx, |ws, cx| ws.side_chats.first().map(|s| s.read(cx).view.entity_id()))
        .expect("the side chat's thread view");
    let s = shown_fitting(cx, &format!("footer-branch-{side}"));
    assert!(s.starts_with('…'), "precondition: the side chat cuts {s:?}");
    assert!(s.ends_with("name-two"), "END_CUT: the chip shows {s:?}");
}
