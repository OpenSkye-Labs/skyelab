//! #143: what a GitHub action says without the folder's login names neither the account nor a path, and a push tried
//! anyway stops there, running `gh` under no account at all.

use super::gh_account::account_gh_dir;
use super::publish_test::thread_and_changes;
use super::worktree_thread_test::{fixture, wait_until};
use gpui::TestAppContext;

fn plain(text: &str, root: &std::path::Path) {
    assert!(text.starts_with(skyelab_core::GITHUB_SIGNED_OUT), "{text}");
    assert!(!text.contains("acme"), "no account id: {text}");
    assert!(!text.contains(&*root.to_string_lossy()), "no path: {text}");
}

#[gpui::test]
fn signed_out_text_is_plain_and_a_push_stops_before_gh(cx: &mut TestAppContext) {
    let mut f = fixture();
    let root = f.project.parent().expect("parent").to_path_buf();
    let e = f.config.github_config_dir(&f.project).expect_err("no login");
    plain(&format!("{e:#}"), &root);

    let gh_dir = root.join("gh-acme");
    std::fs::create_dir_all(&gh_dir).expect("mkdir");
    f.config.accounts[0].gh_config_dir = Some(gh_dir.clone());
    let e = account_gh_dir(&f.config, &f.project, "acme").expect_err("no login");
    plain(&format!("{e:#}"), &root);

    f.config.accounts[0].gh_config_dir = None;
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    changes.update_in(cx, |c, window, cx| c.push(window, cx));
    wait_until(cx, "push refused", |cx| {
        changes.read_with(cx, |c, _| c.publish_error.is_some())
    });
    let e = changes.read_with(cx, |c, _| c.publish_error.clone()).expect("refused");
    plain(&e, &root);
    let gh_ran = walkdir(&root).any(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("fake-gh.")));
    assert!(!gh_ran, "gh ran under some account's config dir");
}

fn walkdir(dir: &std::path::Path) -> impl Iterator<Item = std::path::PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p.clone());
            }
            out.push(p);
        }
    }
    out.into_iter()
}
