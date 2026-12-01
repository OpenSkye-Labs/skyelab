//! Acceptance (#141, criterion 9): onboarding's Import projects step ticks nothing by itself; a folder above another
//! listed folder gets no account, can't be ticked until one is picked, and a pick ticks it.

use super::onboarding::Step;
use super::onboarding_test::rig;
use super::threads_test::wait_until;
use gpui::TestAppContext;
use std::path::{Path, PathBuf};

/// `n` recent Claude sessions of the account in `dir` that ran in `cwd`.
fn sessions(dir: &Path, cwd: &Path, n: usize) {
    let d = dir.join("projects").join(skyelab_agent::import::claude_dir_name(cwd));
    std::fs::create_dir_all(&d).expect("mkdir");
    for i in 0..n {
        let line = format!("{{\"type\":\"user\",\"cwd\":{:?}}}\n", cwd.to_str().expect("utf8"));
        std::fs::write(d.join(format!("s{i}.jsonl")), line).expect("write");
    }
}

fn repo(path: &Path) {
    std::fs::create_dir_all(path.join(".git")).expect("mkdir");
    std::fs::write(path.join(".git/HEAD"), "ref: refs/heads/main\n").expect("head");
}

#[gpui::test]
fn import_projects_starts_unticked_and_a_parent_waits_for_a_pick(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let h = rig.home.clone();
    let p = |name: &str| -> PathBuf { h.join("work").join(name) };
    for name in ["recent", "outer", "outer/inner"] {
        repo(&p(name));
        sessions(&h.join(".claude"), &p(name), 3);
    }
    rig.add("claude", cx);
    cx.run_until_parked();
    rig.setup.update(cx, |o, cx| o.go(Step::Import, cx));
    let setup = rig.setup.clone();
    wait_until(cx, "the scan", |cx| {
        setup.read_with(cx, |o, _| !o.import.rows.is_empty() && !o.import.scanning)
    });
    let row = |path: PathBuf, cx: &mut gpui::VisualTestContext| {
        rig.setup.read_with(cx, |o, _| {
            let r = o.import.rows.iter().find(|r| r.cand.path == path).expect("listed");
            (r.checked, r.account.clone())
        })
    };

    assert_eq!(row(p("recent"), cx), (false, Some("claude".into())), "a recent repo isn't ticked by itself");
    assert_eq!(row(p("outer/inner"), cx), (false, Some("claude".into())));
    assert_eq!(row(p("outer"), cx), (false, None), "a parent of another listed folder gets no account");

    rig.setup.update(cx, |o, cx| o.toggle_row(&p("outer"), cx));
    assert_eq!(row(p("outer"), cx), (false, None), "no account: a click doesn't tick it");
    rig.setup.update(cx, |o, cx| o.set_row_account(&p("outer"), "claude", cx));
    assert_eq!(row(p("outer"), cx), (true, Some("claude".into())), "the pick ticks it");
    assert!(!row(p("recent"), cx).0, "other rows stay as they were");
}
