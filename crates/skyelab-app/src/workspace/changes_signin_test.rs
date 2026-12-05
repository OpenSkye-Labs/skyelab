//! #143: the Changes tab says when the folder's account has no GitHub login, offers Sign in on that account, and
//! keeps Push and the PR buttons inert until then; Commit still works.

use super::changes_clean_tree_test::drawn_id;
use super::git_menu_signin_test::{node, node_id};
use super::publish_test::thread_and_changes;
use super::worktree_thread_test::{fixture, wait_until};
use gpui::{Modifiers, TestAppContext};

#[gpui::test]
fn a_signed_out_account_gets_sign_in_and_inert_github_buttons(cx: &mut TestAppContext) {
    let f = fixture();
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    wait_until(cx, "the login read", |cx| {
        changes.read_with(cx, |c, _| c.gh_out.is_some())
    });
    cx.run_until_parked();
    assert_eq!(changes.read_with(cx, |c, _| c.gh_out.clone()).as_deref(), Some("acme"));
    // A clean tree: only the sign-in, nothing that waits on it (#260).
    assert_eq!(drawn_id(cx, "push"), None, "a clean tree, signed out, offers no Push");

    std::fs::write(f.project.join("new.txt"), "hi\n").expect("write");
    changes.update(cx, |c, cx| c.refresh(cx));
    wait_until(cx, "new.txt listed", |cx| {
        changes.read_with(cx, |c, _| c.changes.as_ref().is_some_and(|ch| !ch.files.is_empty()))
    });
    cx.run_until_parked();
    assert_eq!(node_id(cx, "push").disabled(), Some(true), "Push waits for a login");
    assert_eq!(drawn_id(cx, "pr-form-open"), None, "Pull request… waits unseen: the note says why (#260)");
    // Commit waits only for its message (#290), never for a login.
    let field = node(cx, "Commit message").bounds().center();
    cx.simulate_click(field, Modifiers::none());
    cx.simulate_input("Add new.txt");
    cx.run_until_parked();
    assert_eq!(node_id(cx, "commit").disabled(), None, "Commit needs no login");

    let sign_in = node(cx, "Sign in to GitHub").bounds().center();
    cx.simulate_click(sign_in, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        node(cx, "GitHub set up: acme").focused(),
        Some(true),
        "Sign in lands on the folder's own account"
    );
}

#[gpui::test]
fn a_signed_in_account_keeps_push(cx: &mut TestAppContext) {
    let mut f = fixture();
    let gh_dir = f.project.parent().expect("parent").join("gh-acme");
    std::fs::create_dir_all(&gh_dir).expect("mkdir");
    std::fs::write(gh_dir.join("hosts.yml"), "github.com:\n").expect("hosts");
    std::fs::write(gh_dir.join("fake-login"), "octo").expect("login");
    f.config.accounts[0].gh_config_dir = Some(gh_dir);
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    wait_until(cx, "the diff loaded", |cx| {
        changes.read_with(cx, |c, _| c.changes.is_some())
    });
    cx.run_until_parked();
    assert_eq!(changes.read_with(cx, |c, _| c.gh_out.clone()), None);
    assert_eq!(node_id(cx, "push").disabled(), None);
    assert_eq!(node_id(cx, "pr-form-open").disabled(), None);
}
