//! #349's review of the `#` menu: the account check runs before any git or gh, a repo pull request is attached only
//! under the account whose gh listed it, a PR linked only to another account's thread stays a repo row, and a read
//! for a menu that closed never runs into another one.

use super::composer_context_pick::{linked_prs, read_repo_prs};
use super::composer_menu::{ContextPick, MenuKind};
use crate::workspace::worktree_thread_test::{fixture, open_thread, wait_until};
use skyelab_core::Binding;
use skyelab_store::NewThread;
use std::path::Path;

/// A folder the composer's account may not run in: the repo PR read refuses it before git looks at the folder.
#[test]
fn a_refused_account_never_reaches_git() {
    let mut f = fixture();
    let plain = f.project.parent().expect("root").join("not a repo");
    std::fs::create_dir_all(&plain).expect("mkdir");
    let mut b = Binding::new(plain.clone(), "other".into());
    b.disabled = vec!["acme".into()];
    f.config.add_binding(b).expect("bind");
    let err = read_repo_prs(&f.config, &plain, "acme", Path::new("gh"), &[], "")
        .expect_err("refused");
    // Git first would fail as "not a repo" (`skyelab_git::Error`); the account check fails as itself.
    assert!(
        err.downcast_ref::<skyelab_git::Error>().is_none(),
        "GIT_BEFORE_CHECK_USE: {err:#}"
    );
}

#[gpui::test]
fn a_pr_listed_by_another_account_is_never_attached(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    let pick = |account: &str| ContextPick::RepoPr {
        number: 7,
        url: "https://github.com/acme/demo/pull/7".into(),
        account: account.into(),
    };
    thread.update(cx, |t, cx| t.add_context_pick(pick("other"), cx));
    cx.run_until_parked();
    assert!(
        thread.read_with(cx, |t, _| t.composer.contexts.is_empty()),
        "PICK_UNDER_ANOTHER_ACCOUNT"
    );
    thread.update(cx, |t, cx| t.add_context_pick(pick("acme"), cx));
    wait_until(cx, "acme's own pick", |cx| {
        thread.read_with(cx, |t, _| t.composer.contexts.len() == 1)
    });
}

#[test]
fn only_this_accounts_linked_prs_leave_the_repo_rows() {
    let f = fixture();
    let s = f.store.lock().expect("store");
    let project = s.create_project("repo", &f.project).expect("project").id;
    for (title, account, url) in [
        ("mine", "acme", "https://github.com/acme/demo/pull/1"),
        ("theirs", "other", "https://github.com/acme/demo/pull/2"),
    ] {
        let t = s
            .create_thread(&NewThread {
                project_id: project,
                title,
                cwd: &f.project,
                account_id: account,
                status: "idle",
            })
            .expect("thread");
        s.set_thread_pr_url(t.id, Some(url)).expect("pr");
    }
    let threads = s.list_threads(project).expect("threads");
    assert_eq!(
        linked_prs(&threads, "acme", &f.config, &f.project),
        ["https://github.com/acme/demo/pull/1"],
        "PR #2 is linked only to other's thread: acme still sees it as a repo row"
    );
}

/// A `#` menu reopened in the same place before the last one's pull request read lands: that read is dropped with
/// its menu, never filling the new one (which lists with its own read).
#[gpui::test]
fn a_read_for_a_closed_menu_fills_no_other(cx: &mut gpui::TestAppContext) {
    let mut f = fixture();
    let root = f.project.parent().expect("root").to_path_buf();
    let ok = std::process::Command::new("git")
        .args(["remote", "add", "origin", "https://github.com/acme/demo.git"])
        .current_dir(&f.project)
        .status()
        .expect("git")
        .success();
    assert!(ok);
    let gh = root.join("gh-acme");
    std::fs::create_dir_all(&gh).expect("mkdir");
    std::fs::write(gh.join("fake-login"), "octo").expect("login");
    std::fs::write(gh.join("hosts.yml"), "github.com:\n").expect("hosts");
    f.config.accounts[0].gh_config_dir = Some(gh.clone());
    let (_ws, thread, cx) = open_thread(&f, cx);
    let fake =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-git/tests/fixtures/fake-gh.sh");
    cx.update(|_, cx| cx.set_global(crate::workspace::GhBin(fake)));
    // Opened as `prompt_changed` opens one, its thread rows in (an empty list).
    let menu = || super::composer_state::Menu {
        kind: MenuKind::Context,
        start: 0,
        query: String::new(),
        items: Some(std::sync::Arc::new(Vec::new())),
        rows: Vec::new(),
        selected: 0,
        ranked: None,
        _rank: None,
        _prs: None,
        _search: None,
    };
    thread.update(cx, |t, cx| {
        t.composer.menu = Some(menu());
        t.load_repo_prs(cx);
        t.composer.menu = Some(menu()); // closed and reopened at the same offset
    });
    cx.run_until_parked();
    let pr_rows = thread.read_with(cx, |t, _| {
        let m = t.composer.menu.as_ref().expect("menu");
        (m.items.as_deref().into_iter().flatten())
            .filter(|i| matches!(i.context, Some(ContextPick::RepoPr { .. })))
            .count()
    });
    assert_eq!(pr_rows, 0, "LATE_READ_FILLED_THE_REOPENED_MENU");
}
