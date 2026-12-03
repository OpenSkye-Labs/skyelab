//! A GitHub login that ends while the Changes tab is open re-enables Push there: the login terminal's end (and a saved
//! accounts.toml) call `github_login_changed`, since the account's GitHub folder is outside the folder watch.

use super::git_menu_signin_test::node_id;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use super::thread_worktree::OpenChanges;
use super::*;
use gpui::TestAppContext;

#[gpui::test]
fn a_login_ending_with_the_changes_tab_open_enables_push(cx: &mut TestAppContext) {
    let mut f = fixture();
    let gh_dir = f.project.parent().expect("parent").join("gh-acme");
    std::fs::create_dir_all(&gh_dir).expect("mkdir");
    f.config.accounts[0].gh_config_dir = Some(gh_dir.clone());
    // A change to commit: on a clean tree, signed out, the box shows only the sign-in (#260).
    std::fs::write(f.project.join("new.txt"), "hi\n").expect("write");
    let (ws, thread, cx) = open_thread(&f, cx);
    let fake_gh =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-git/tests/fixtures/fake-gh.sh");
    cx.update(|_, cx| cx.set_global(GhBin(fake_gh)));
    send(cx);
    wait_until(cx, "the turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    wait_until(cx, "signed out read", |cx| {
        changes.read_with(cx, |c, _| c.gh_out.is_some())
    });
    cx.run_until_parked();
    assert_eq!(node_id(cx, "push").disabled(), Some(true));

    std::fs::write(gh_dir.join("hosts.yml"), "github.com:\n").expect("hosts");
    std::fs::write(gh_dir.join("fake-login"), "octo").expect("login");
    ws.update(cx, |ws, cx| ws.github_login_changed(cx));

    wait_until(cx, "STALE_SIGNED_OUT: the Changes tab noticing the new login", |cx| {
        changes.read_with(cx, |c, _| c.gh_out.is_none())
    });
    cx.run_until_parked();
    assert_eq!(node_id(cx, "push").disabled(), None, "Push works once signed in");
}
