//! #143: when the folder's account has no GitHub login, the Commit & push page says so in one plain sentence, offers
//! Sign in to GitHub on that account, and leaves only Commit working.

use super::layout::ToggleThreadDetails;
use super::publish_test::thread_and_changes;
use super::worktree_thread_test::{Fixture, fixture, wait_until};
use crate::ui::test_support::ElementSnapshot;
use gpui::{Modifiers, Role, TestAppContext, VisualTestContext};

pub(super) fn node(cx: &mut VisualTestContext, label: &str) -> ElementSnapshot {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label))
        .unwrap_or_else(|| panic!("{label} is drawn"))
}

/// The node drawn by the element with id `id` (a label can repeat: the Changes tab has its own Push).
pub(super) fn node_id(cx: &mut VisualTestContext, id: &'static str) -> ElementSnapshot {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name(id.into())))
        .unwrap_or_else(|| panic!("{id} is drawn"))
}

fn git_page_signed_out(f: &Fixture, button: &str, cx: &mut TestAppContext) {
    let (thread, _changes, cx) = thread_and_changes(f, cx);
    cx.dispatch_action(ToggleThreadDetails);
    thread.update(cx, |t, cx| t.open_git_menu(cx));
    wait_until(cx, "the login line answered", |cx| {
        thread.read_with(cx, |t, _| t.details.gh_login.is_some())
    });
    cx.run_until_parked();

    let line = node(cx, skyelab_core::GITHUB_SIGNED_OUT);
    assert_eq!(line.role(), Some(Role::Label));
    for blocked in [
        "details-git-commit-push",
        "details-git-push",
        "details-git-pull",
        "details-git-open-pr",
    ] {
        let row = node_id(cx, blocked);
        assert_eq!(row.disabled(), Some(true), "{blocked} waits for a login");
        assert!(
            row.description().is_some_and(|d| d.contains("Sign in to GitHub")),
            "{blocked} says why"
        );
    }
    let commit = node_id(cx, "details-git-commit");
    assert_eq!(commit.disabled(), None, "Commit needs no login");

    let sign_in = node_id(cx, "details-git-sign-in").bounds().center();
    cx.simulate_click(sign_in, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        node(cx, button).focused(),
        Some(true),
        "Sign in lands on the folder's own account"
    );
}

#[gpui::test]
fn an_account_without_a_github_folder_gets_sign_in(cx: &mut TestAppContext) {
    git_page_signed_out(&fixture(), "GitHub set up: acme", cx);
}

#[gpui::test]
fn an_account_whose_github_folder_has_no_login_gets_sign_in(cx: &mut TestAppContext) {
    let mut f = fixture();
    let gh_dir = f.project.parent().expect("parent").join("gh-acme");
    std::fs::create_dir_all(&gh_dir).expect("mkdir");
    f.config.accounts[0].gh_config_dir = Some(gh_dir);
    git_page_signed_out(&f, "GitHub log in: acme", cx);
}
