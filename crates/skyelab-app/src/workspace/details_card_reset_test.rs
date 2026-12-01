//! Acceptance (#159): the thread details card always opens on its top page, even when it was closed while showing
//! another thread; a project script picked from the card starts and closes it.

use super::center::Page;
use super::layout::ToggleThreadDetails;
use super::thread_details::Page as CardPage;
use super::threads_test::{fixture, open_workspace, project_thread, setup};
use super::worktree_thread_test::{fixture as repo_fixture, open_thread, wait_until};
use super::*;
use super::thread::ThreadViewEvent;
use gpui::{TestAppContext, VisualTestContext};

fn card_page(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> CardPage {
    view.read_with(cx, |v, _| v.details.page)
}

fn show(ws: &Entity<Workspace>, view: &Entity<ThreadView>, cx: &mut VisualTestContext) {
    ws.update_in(cx, |ws, window, cx| {
        ws.show(Page::Thread(view.downgrade()), window, cx)
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_card_reopens_on_its_top_page(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let a = project_thread(&f, &ws, cx);

    // Same thread: Commit & push, close, reopen.
    cx.dispatch_action(ToggleThreadDetails);
    a.update(cx, |t, cx| t.open_git_menu(cx));
    assert_eq!(card_page(&a, cx), CardPage::Git);
    cx.dispatch_action(ToggleThreadDetails);
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    assert_eq!(card_page(&a, cx), CardPage::Main, "same thread");

    // A on Commit & push, closed while B shows, reopened on A.
    a.update(cx, |t, cx| t.open_git_menu(cx));
    cx.dispatch_action(NewThread);
    cx.run_until_parked();
    let b = ws
        .read_with(cx, |ws, _| ws.open_threads.last().cloned())
        .expect("B");
    assert_ne!(a, b);
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    show(&ws, &a, cx);
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.details_open));
    assert_eq!(card_page(&a, cx), CardPage::Main, "closed on another thread");
}

#[gpui::test]
fn a_script_run_from_the_card_closes_it(cx: &mut TestAppContext) {
    let f = repo_fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    let project = ws.read_with(cx, |ws, _| ws.project.clone().expect("project"));
    f.store
        .lock()
        .expect("lock")
        .add_project_script(project.id, "Hello", "true", false)
        .expect("add");
    ws.update(cx, |ws, cx| ws.load_scripts(cx));
    let menu = thread.read_with(cx, |t, _| t.scripts.clone());
    menu.update(cx, |m, cx| m.set_open(true, cx));
    wait_until(cx, "the Run menu's list", |cx| {
        menu.read_with(cx, |m, _| m.scripts.len() == 1)
    });
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.details_open));

    // What picking it in the menu sends.
    let script = menu.read_with(cx, |m, _| m.scripts[0].clone());
    thread.update(cx, |_, cx| cx.emit(ThreadViewEvent::RunScript(Box::new(script))));
    cx.run_until_parked();
    assert!(!ws.read_with(cx, |ws, _| ws.details_open), "the card closed");
}
