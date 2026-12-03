//! #260 item 1: on a clean working tree the commit box collapses. No Commit message field and no commit button;
//! signed out of GitHub, only the sign-in note and its button; signed in, one row with Push and Pull request….

use super::git_menu_signin_test::node;
use super::publish_test::thread_and_changes;
use super::worktree_thread_test::{fixture, wait_until};
use crate::ui::test_support::snapshots;
use gpui::{TestAppContext, VisualTestContext};

pub(super) fn drawn_id(cx: &mut VisualTestContext, id: &'static str) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name(id.into())))
        .map(|s| s.bounds())
}

fn labelled(cx: &mut VisualTestContext, label: &str) -> bool {
    cx.update(|window, _| snapshots(window)).into_iter().any(|s| s.label() == Some(label))
}

fn clean(changes: &gpui::Entity<super::changes::ChangesView>, cx: &mut VisualTestContext) -> bool {
    changes.read_with(cx, |c, _| c.changes.as_ref().is_some_and(|ch| ch.files.is_empty()) && !c.busy)
}

#[gpui::test]
fn a_clean_tree_signed_out_shows_only_the_sign_in(cx: &mut TestAppContext) {
    let f = fixture();
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    wait_until(cx, "the login read on a clean tree", |cx| {
        changes.read_with(cx, |c, _| c.gh_out.is_some()) && clean(&changes, cx)
    });
    cx.run_until_parked();
    node(cx, "Sign in to GitHub");
    assert!(!labelled(cx, "Commit message"), "CHROME: the commit message field on a clean tree");
    for id in ["commit", "push", "pr-form-open"] {
        assert_eq!(drawn_id(cx, id), None, "CHROME: {id} on a clean, signed-out tree");
    }
}

#[gpui::test]
fn a_clean_tree_signed_in_shows_push_and_pull_request_on_one_row(cx: &mut TestAppContext) {
    let mut f = fixture();
    let gh_dir = f.project.parent().expect("parent").join("gh-acme");
    std::fs::create_dir_all(&gh_dir).expect("mkdir");
    std::fs::write(gh_dir.join("hosts.yml"), "github.com:\n").expect("hosts");
    std::fs::write(gh_dir.join("fake-login"), "octo").expect("login");
    f.config.accounts[0].gh_config_dir = Some(gh_dir);
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    wait_until(cx, "a clean tree", |cx| clean(&changes, cx));
    cx.run_until_parked();
    assert!(!labelled(cx, "Commit message"), "CHROME: the commit message field on a clean tree");
    assert_eq!(drawn_id(cx, "commit"), None, "CHROME: the commit button on a clean tree");
    let push = drawn_id(cx, "push").expect("Push stays: commits may wait to be pushed");
    let pr = drawn_id(cx, "pr-form-open").expect("Pull request… stays");
    assert!((push.center().y - pr.center().y).abs() < gpui::px(2.), "ONE_ROW: {push:?} vs {pr:?}");
    // The account Push runs under stays named: binding a folder to one account is the point of the app.
    assert!(cx.debug_bounds("pushes-as").is_some(), "NO_ACCOUNT: a clean tree hides who pushes");
}
