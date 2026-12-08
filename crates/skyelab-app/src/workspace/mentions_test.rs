//! Acceptance (#327): `@` lists this project's threads of the composer's account and the other projects it may run
//! in; `#` adds the repo's open pull requests, read with that account's gh (the fake gh only); a thread dragged from
//! the sidebar becomes a thread chip.

use super::composer_context::ChipKind;
use super::composer_context_pick::{at_rows, repo_pr_items};
use super::composer_menu::{ContextPick, MenuItem, MenuKind};
use crate::workspace::worktree_thread_test::{fixture, open_thread, wait_until};
use skyelab_core::Binding;
use skyelab_store::NewThread;
use std::path::Path;

fn labels(
    thread: &gpui::Entity<super::thread::ThreadView>,
    cx: &mut gpui::VisualTestContext,
) -> Vec<(String, String)> {
    thread.read_with(cx, |t, _| {
        let m = t.composer.menu.as_ref().expect("menu");
        let items = m.items.as_ref().expect("items");
        m.rows
            .iter()
            .map(|&i| (items[i].label.clone(), items[i].detail.clone()))
            .collect()
    })
}

/// The fake gh's `pr list` calls under gh config dir `dir`.
fn calls(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("fake-gh.list"))
        .map(|t| t.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

#[gpui::test]
fn at_lists_threads_and_projects_of_this_account(cx: &mut gpui::TestAppContext) {
    let mut f = fixture();
    let root = f.project.parent().expect("root").to_path_buf();
    // Two more projects: one acme may run in, one bound to the other account only.
    let (mine, theirs) = (root.join("zeta mine"), root.join("zeta theirs"));
    for d in [&mine, &theirs] {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    f.config
        .add_binding(Binding::new(mine.clone(), "acme".into()))
        .expect("bind");
    let mut b = Binding::new(theirs.clone(), "other".into());
    b.disabled = vec!["acme".into()];
    f.config.add_binding(b).expect("bind");
    let (ws, thread, cx) = open_thread(&f, cx);
    let project = ws
        .read_with(cx, |ws, _| ws.project.as_ref().map(|p| p.id))
        .expect("project");
    let sibling = {
        let s = f.store.lock().expect("store");
        s.create_project("zeta mine", &mine).expect("project");
        s.create_project("zeta theirs", &theirs).expect("project");
        let new = |title, account| NewThread {
            project_id: project,
            title,
            cwd: &f.project,
            account_id: account,
            status: "idle",
        };
        s.create_thread(&new("other zeta", "other"))
            .expect("thread");
        s.create_thread(&new("zeta sibling", "acme"))
            .expect("thread")
            .id
    };

    cx.simulate_keystrokes("@ z e t a");
    wait_until(cx, "the @ menu", |cx| {
        thread.read_with(cx, |t, _| {
            t.composer
                .menu
                .as_ref()
                .is_some_and(|m| m.kind == MenuKind::Files && m.ranked.is_some())
        })
    });
    let rows = labels(&thread, cx);
    let names: Vec<&str> = rows.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(names, ["zeta mine", "zeta sibling"], "{rows:?}");
    assert!(
        rows[0].1.starts_with("Project · ") && rows[1].1.starts_with("Thread · "),
        "{rows:?}"
    );

    // The thread row adds its chip in place of the token.
    cx.simulate_keystrokes("down enter");
    wait_until(cx, "the thread chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.contexts.len() == 1)
    });
    let chip = thread.read_with(cx, |t, _| t.composer.contexts[0].clone());
    assert_eq!((chip.kind, chip.thread), (ChipKind::Thread, Some(sibling)));
    let prompt = thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
    assert!(!prompt.contains('@'), "{prompt:?}");

    // The project row inserts its folder as a mention, quoted for the space in it.
    cx.simulate_keystrokes("space @ z e t a");
    wait_until(cx, "the @ menu again", |cx| {
        thread.read_with(cx, |t, _| {
            t.composer.menu.as_ref().is_some_and(|m| m.ranked.is_some())
        })
    });
    cx.simulate_keystrokes("enter");
    let prompt = thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
    assert!(
        prompt.ends_with(&format!("@\"{}\" ", mine.display())),
        "{prompt:?}"
    );
}

#[test]
fn at_rows_keep_threads_only_and_quote_spaced_folders() {
    let mut config = skyelab_core::AccountsConfig::default();
    let row = |pick| MenuItem {
        label: "t".into(),
        detail: "1m".into(),
        context: Some(pick),
        ..Default::default()
    };
    config
        .add_account(skyelab_core::Account {
            id: "acme".into(),
            label: "acme".into(),
            config_dir: "/r/.claude".into(),
            provider: Default::default(),
            gh_config_dir: None,
            ssh_agent: false,
        })
        .expect("account");
    config
        .add_binding(Binding::new("/r/a b".into(), "acme".into()))
        .expect("bind");
    config
        .add_binding(Binding::new("/r/c".into(), "acme".into()))
        .expect("bind");
    let project = |id, name: &str, path: &str| skyelab_store::Project {
        id,
        name: name.into(),
        path: path.into(),
        created_at: 0,
    };
    let rows = at_rows(
        vec![row(ContextPick::Thread(1)), row(ContextPick::Pr(1))],
        &[
            project(1, "here", "/r/c"),
            project(2, "ab", "/r/a b"),
            project(3, "loose", "/r/x"),
        ],
        1,
        "acme",
        &config,
    );
    let got: Vec<(&str, &str, &str)> = rows
        .iter()
        .map(|r| (r.label.as_str(), r.detail.as_str(), r.insert.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("t", "Thread · 1m", ""),
            ("ab", "Project · /r/a b", "@\"/r/a b\" "),
            ("loose", "Project · /r/x", "@/r/x ")
        ],
        "the current project stays out (an unbound folder takes any account); a PR row isn't an @ row"
    );
}

#[test]
fn repo_pr_rows_skip_linked_and_foreign_links() {
    let pr = |n: u64, url: &str| skyelab_git::PrRow {
        number: n,
        title: format!("title {n}"),
        url: url.into(),
        author: "octo".into(),
        draft: false,
        checks: skyelab_git::Checks::None,
        review: skyelab_git::Review::None,
        updated_at: String::new(),
        head: None,
        head_ref: String::new(),
        base_ref: String::new(),
        state: skyelab_git::PrState::Open,
    };
    let rows = [
        pr(1, "https://github.com/a/b/pull/1"),
        pr(2, "https://github.com/a/b/pull/2"),
        pr(3, "https://evil.example/pull/3"),
    ];
    let items = repo_pr_items(&rows, &["https://github.com/a/b/pull/1".into()], "acme");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].label, "PR #2 · title 2");
    assert_eq!(
        items[0].context,
        Some(ContextPick::RepoPr {
            number: 2,
            url: "https://github.com/a/b/pull/2".into(),
            account: "acme".into(),
        })
    );
}

#[gpui::test]
fn hash_lists_the_repos_pull_requests_with_the_accounts_gh(cx: &mut gpui::TestAppContext) {
    let mut f = fixture();
    let root = f.project.parent().expect("root").to_path_buf();
    let ok = std::process::Command::new("git")
        .args([
            "remote",
            "add",
            "origin",
            "https://github.com/acme/demo.git",
        ])
        .current_dir(&f.project)
        .status()
        .expect("git")
        .success();
    assert!(ok);
    let gh = root.join("gh-acme");
    std::fs::create_dir_all(&gh).expect("mkdir");
    std::fs::write(gh.join("fake-login"), "octo").expect("login");
    std::fs::write(gh.join("hosts.yml"), "github.com:\n").expect("hosts");
    std::fs::write(
        gh.join("fake-prs.json"),
        r#"[{"number":41,"title":"Fix the flaky watch","url":"https://github.com/acme/demo/pull/41"}]"#,
    )
    .expect("fixture");
    f.config.accounts[0].gh_config_dir = Some(gh.clone());
    let (_ws, thread, cx) = open_thread(&f, cx);
    let fake =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-git/tests/fixtures/fake-gh.sh");
    cx.update(|_, cx| cx.set_global(crate::workspace::GhBin(fake)));

    cx.simulate_keystrokes("# f l a k y");
    wait_until(cx, "the repo's PR row", |cx| {
        thread.read_with(cx, |t, _| {
            t.composer
                .menu
                .as_ref()
                .is_some_and(|m| m.ranked.is_some() && !m.rows.is_empty())
        })
    });
    assert_eq!(
        labels(&thread, cx),
        [(
            "PR #41 · Fix the flaky watch".to_owned(),
            "Pull request · ".to_owned()
        )]
    );
    let listed = calls(&gh);
    assert!(
        listed.iter().all(|c| c.contains("github.com/acme/demo")),
        "{listed:?}"
    );
    cx.simulate_keystrokes("enter");
    wait_until(cx, "the PR chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.contexts.len() == 1)
    });
    let chip = thread.read_with(cx, |t, _| t.composer.contexts[0].clone());
    assert_eq!(
        (chip.kind, chip.label.as_ref(), chip.text.as_str()),
        (
            ChipKind::PullRequest,
            "acme/demo#41",
            "URL: https://github.com/acme/demo/pull/41"
        )
    );
    assert_eq!(chip.bound, Some(("acme".into(), f.project.clone())));

    // The other account's composer never calls acme's gh: no login of its own, so no PR rows.
    std::fs::remove_file(gh.join("fake-gh.list")).ok();
    let mut rebound = f.config.clone();
    rebound.bindings.retain(|b| b.path != f.project);
    rebound
        .add_binding(Binding::new(f.project.clone(), "other".into()))
        .expect("rebind");
    thread.update(cx, |t, cx| t.set_config(rebound, cx));
    cx.simulate_keystrokes("space #");
    wait_until(cx, "the # menu", |cx| {
        thread.read_with(cx, |t, _| {
            t.composer.menu.as_ref().is_some_and(|m| m.ranked.is_some())
        })
    });
    cx.run_until_parked();
    assert!(labels(&thread, cx).is_empty());
    assert!(calls(&gh).is_empty(), "acme's gh stays unused");
}

#[gpui::test]
fn dragging_a_sidebar_thread_onto_the_composer_adds_its_chip(cx: &mut gpui::TestAppContext) {
    use crate::ui::test_support::snapshots;
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, point, px};

    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    let project = ws
        .read_with(cx, |ws, _| ws.project.as_ref().map(|p| p.id))
        .expect("project");
    let sibling = {
        let s = f.store.lock().expect("store");
        let new = NewThread {
            project_id: project,
            title: "dragged sibling",
            cwd: &f.project,
            account_id: "acme",
            status: "idle",
        };
        s.create_thread(&new).expect("thread").id
    };
    ws.update(cx, |ws, cx| ws.load_threads(cx));
    let row = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, _| {
            snapshots(window)
                .iter()
                .find(|s| s.label().is_some_and(|l| l.contains("dragged sibling")) && s.visible())
                .map(|s| s.bounds().center())
        })
    };
    wait_until(cx, "the sidebar row", |cx| row(cx).is_some());
    let from = row(cx).expect("row");
    let to = cx.update(|window, _| {
        snapshots(window)
            .iter()
            .find(|s| s.label() == Some("Message prompt"))
            .expect("the composer's prompt")
            .bounds()
            .center()
    });
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: from,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    for at in [from + point(px(8.), px(0.)), to, to] {
        cx.simulate_event(MouseMoveEvent {
            position: at,
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::none(),
        });
    }
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: to,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    wait_until(cx, "the dropped thread's chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.contexts.len() == 1)
    });
    let chip = thread.read_with(cx, |t, _| t.composer.contexts[0].clone());
    assert_eq!((chip.kind, chip.thread), (ChipKind::Thread, Some(sibling)));
    let prompt = thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
    assert!(prompt.starts_with("[dragged sibling]("), "{prompt:?}");
}
