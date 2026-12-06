//! A thread's own git and GitHub actions run under the thread's account, never the folder's default account.

use super::gh_account::account_gh_dir;
use super::publish_test::{error, thread_and_changes};
use super::worktree_thread_test::{Fixture, fixture, wait_until};
use super::*;
use gpui::TestAppContext;
use skyelab_core::Binding;
use std::path::PathBuf;

/// A signed-in gh dir for `id`, as gh leaves it.
fn gh_dir(f: &Fixture, id: &str) -> PathBuf {
    let dir = f.project.parent().expect("parent").join(format!("gh-{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("fake-login"), format!("{id}-login")).expect("login");
    std::fs::write(dir.join("hosts.yml"), "github.com:\n").expect("hosts");
    dir
}

/// accounts.toml with the folder's default moved to "other", as saved now (the thread keeps running under acme).
fn default_to_other(f: &Fixture, config: &AccountsConfig, cx: &mut gpui::VisualTestContext) -> AccountsConfig {
    let accounts = f.project.parent().expect("parent").join("accounts.toml");
    let mut moved = config.clone();
    moved.remove_binding(&f.project).expect("unbind");
    moved
        .add_binding(Binding::new(f.project.clone(), "other".into()))
        .expect("rebind");
    moved.save(&accounts).expect("save");
    cx.update(|_, cx| cx.set_global(AccountsFile(accounts)));
    moved
}

#[gpui::test]
fn thread_push_uses_the_threads_gh_not_the_folder_default(cx: &mut TestAppContext) {
    let mut f = fixture();
    f.config.accounts[0].gh_config_dir = Some(gh_dir(&f, "acme"));
    f.config.accounts[1].gh_config_dir = Some(gh_dir(&f, "other"));
    let config = f.config.clone();
    let (thread, _changes, cx) = thread_and_changes(&f, cx);
    default_to_other(&f, &config, cx);

    thread.update(cx, |t, cx| t.open_git_menu(cx));
    wait_until(cx, "the login line answered", |cx| {
        thread.read_with(cx, |t, _| t.details.gh_login.is_some())
    });
    let line = thread.read_with(cx, |t, _| t.details.gh_login.clone()).expect("answered");
    assert_eq!(line, "Pushes as @acme-login", "the thread's own login, not the folder default's");
}

#[gpui::test]
fn thread_pr_merge_and_watch_use_the_threads_gh(cx: &mut TestAppContext) {
    let mut f = fixture();
    let acme_gh = gh_dir(&f, "acme");
    f.config.accounts[0].gh_config_dir = Some(acme_gh.clone()); // "other" has no GitHub login at all
    let config = f.config.clone();
    let (_thread, _changes, cx) = thread_and_changes(&f, cx);
    let saved = default_to_other(&f, &config, cx);
    assert_eq!(
        account_gh_dir(&saved, &f.project, "acme").expect("acme's gh, for PR merge and review"),
        acme_gh
    );
    let gh = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-git/tests/fixtures/fake-gh.sh");
    let view = super::pr_watch::read_pr(&saved, &f.project, "acme", "https://github.com/o/r/pull/1", &gh);
    assert!(
        matches!(view, super::pr_watch::PrView::Status(_)),
        "the watcher reads the PR with acme's login, not the default's (signed out): {view:?}"
    );
}

#[gpui::test]
fn thread_without_gh_login_refuses_push(cx: &mut TestAppContext) {
    let mut f = fixture();
    f.config.accounts[1].gh_config_dir = Some(gh_dir(&f, "other")); // only the folder's new default has GitHub
    let config = f.config.clone();
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    default_to_other(&f, &config, cx);
    changes.update_in(cx, |c, window, cx| c.push(window, cx));
    wait_until(cx, "push refused", |cx| error(&changes, cx).is_some());
    let e = error(&changes, cx).expect("error");
    assert!(
        e.contains("isn't signed in to GitHub"),
        "refused for acme's missing login, never pushed as the default's: {e}"
    );
}

#[gpui::test]
fn commit_hooks_run_with_the_threads_env_not_the_folder_default(cx: &mut TestAppContext) {
    let f = fixture();
    let config = f.config.clone();
    let (_thread, _changes, cx) = thread_and_changes(&f, cx);
    let saved = default_to_other(&f, &config, cx);
    let (env, hooks) =
        super::changes_hooks::hook_env(&saved, &f.project, "acme").expect("acme may still run here");
    let home = env
        .iter()
        .find(|(k, _)| k == "CLAUDE_CONFIG_DIR")
        .map(|(_, v)| v.clone());
    assert_eq!(home, Some(f.config.accounts[0].config_dir.clone().into_os_string()));
    assert_ne!(hooks, Some(true), "the default (other) may run here, so its agents could have written hooks");

    let mut unbound = saved.clone();
    unbound.bindings.clear();
    assert!(
        super::changes_hooks::hook_env(&unbound, &f.project, "acme").is_ok(),
        "an unbound folder's thread can still commit"
    );
}
