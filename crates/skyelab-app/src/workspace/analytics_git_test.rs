//! Analytics from the git and GitHub flows (fake agent, fake gh, never a real remote): Commit, Push, Open PR and a PR
//! merge each log their result, and a thread's title generation logs its kind and time.

use super::changes_model_test::git;
use super::pr_actions::tests::{github, thread_dialog};
use super::publish_test::{error, set_input, set_text, thread_and_changes};
use super::worktree_thread_test::{fixture, wait_until};
use crate::analytics::{self, Sink, Start};
use gpui::{TestAppContext, VisualTestContext};
use std::path::{Path, PathBuf};

fn log_to(dir: &Path) -> PathBuf {
    let log = dir.join("events.jsonl");
    analytics::start(Start {
        consent: Some(true),
        sink: Some(Sink::Log),
        dir: Some(dir.join("data")),
        log: Some(log.clone()),
    });
    log
}

fn props_of(log: &Path, name: &str) -> Option<serde_json::Value> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("json"))
        .find(|e| e["event"] == name)
        .map(|e| e["properties"].clone())
}

#[gpui::test]
fn commit_push_and_open_pr_are_logged(cx: &mut TestAppContext) {
    let sink = tempfile::tempdir().expect("tempdir");
    let log = log_to(sink.path());
    let mut f = fixture();
    let gh_dir = f.project.parent().expect("parent").join("gh-acme");
    std::fs::create_dir_all(&gh_dir).expect("mkdir");
    f.config.accounts[0].gh_config_dir = Some(gh_dir);
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    for (k, v) in [
        ("user.name", "t"),
        ("user.email", "t@example.com"),
        ("commit.gpgsign", "false"),
    ] {
        git(&f.project, &["config", k, v]);
    }
    std::fs::write(f.project.join("new.txt"), "hi\n").expect("write");
    changes.update(cx, |c, cx| c.refresh(cx));
    wait_until(cx, "new.txt listed", |cx| {
        changes.read_with(cx, |c, _| {
            c.changes
                .as_ref()
                .is_some_and(|ch| ch.files.iter().any(|f| f.path.ends_with("new.txt")))
        })
    });
    set_text(
        &changes.read_with(cx, |c, _| c.commit_message.clone()),
        "Add new.txt",
        cx,
    );
    changes.update_in(cx, |c, window, cx| c.commit(window, cx));
    wait_until(cx, "committed", |_| props_of(&log, "git_commit").is_some());
    assert_eq!(error(&changes, cx), None);
    assert_eq!(props_of(&log, "git_commit").expect("commit")["ok"], true);

    // No remote: the push fails past the login check, as a fixed failure kind.
    changes.update_in(cx, |c, window, cx| c.push(window, cx));
    wait_until(cx, "pushed", |_| props_of(&log, "git_push").is_some());
    let push = props_of(&log, "git_push").expect("push");
    assert_eq!(push["ok"], false);
    let kinds = skyelab_core::analytics::allowed_values("failure");
    assert!(push["failure"].as_str().is_some_and(|f| kinds.contains(&f)), "{push}");

    set_input(
        &changes.read_with(cx, |c, _| c.pr_title.clone()),
        "Add new.txt",
        cx,
    );
    changes.update_in(cx, |c, window, cx| c.open_pr(window, cx));
    wait_until(cx, "pr opened", |_| props_of(&log, "pr_opened").is_some());
    assert_eq!(props_of(&log, "pr_opened").expect("pr")["ok"], true);
    assert_eq!(
        props_of(&log, "page_opened").expect("the Changes tab")["page"],
        "changes"
    );
}

#[gpui::test]
fn a_title_generation_is_logged(cx: &mut TestAppContext) {
    use super::threads_test::{fixture, open_workspace, project_thread, setup, type_and_send, wait_done};
    let sink = tempfile::tempdir().expect("tempdir");
    let log = log_to(sink.path());
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.update(|_, cx| {
        cx.set_global(super::thread_extras::prefs::ThreadPrefs {
            path: None,
            settings: skyelab_core::ThreadSettings {
                generate_titles: true,
                ..Default::default()
            },
            diff: Default::default(),
            terminal: Default::default(),
            visual: Default::default(),
            dictation_locales: Vec::new(),
        })
    });
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    super::threads_test::wait_until(cx, "the title", |_| {
        props_of(&log, "generation_completed").is_some()
    });
    let generated = props_of(&log, "generation_completed").expect("title");
    assert_eq!(generated["kind"], "title");
    assert_eq!(generated["ok"], true);
    assert!(generated["duration_ms"].is_number());
}

#[gpui::test]
fn a_pr_merge_is_logged(cx: &mut TestAppContext) {
    let sink = tempfile::tempdir().expect("tempdir");
    let log = log_to(sink.path());
    let (r, cx) = super::manage_harness::rig(cx);
    github(&r, cx);
    let (_, dialog) = thread_dialog(&r, cx);
    let press = |cx: &mut VisualTestContext| {
        dialog.update_in(cx, |d, window, cx| d.press_merge(window, cx));
        cx.run_until_parked();
    };
    press(cx);
    press(cx);
    super::threads_test::wait_until(cx, "merged", |_| props_of(&log, "pr_merged").is_some());
    assert_eq!(props_of(&log, "pr_merged").expect("merge")["ok"], true);
}
