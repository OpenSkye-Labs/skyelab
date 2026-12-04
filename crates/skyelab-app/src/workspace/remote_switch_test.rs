//! Another device's branch switch (1.14), answered by this machine as its own picker would switch: a clean folder
//! switches, a new branch is made and checked out, and a dirty folder or a working agent refuses it, changing nothing.

use super::*;
use skyelab_protocol::{GitOp, GitReply};

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.test"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git");
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn ask(
    ws: &Entity<Workspace>,
    row: &skyelab_store::Thread,
    op: GitOp,
    cx: &mut VisualTestContext,
) -> Result<GitReply, RpcError> {
    let (reply, answer) = flume::bounded(1);
    let dir = std::fs::canonicalize(&row.cwd).expect("dir");
    ws.update(cx, |ws, cx| ws.remote_git(Some(row.id), dir, op, reply, cx));
    wait_until(cx, "the switch's answer", |_| !answer.is_empty());
    answer.try_recv().expect("answered")
}

#[gpui::test]
fn a_switch_runs_like_the_pickers_and_never_under_live_work_or_over_changes(
    cx: &mut TestAppContext,
) {
    setup(cx);
    let f = fixture(true);
    let dir = f.project_dir.clone();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join(".git/info/exclude"), ".fake*\n").expect("exclude");
    git(&dir, &["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&dir, &["branch", "dev"]);
    let (row, ws, cx) = stopped_thread(&f, cx);
    let branch = || git(&dir, &["branch", "--show-current"]);

    let switch = |b: &str| GitOp::Switch { branch: b.into() };
    assert!(matches!(ask(&ws, &row, switch("dev"), cx), Ok(GitReply::Done { .. })));
    assert_eq!(branch(), "dev");
    let create = GitOp::CreateBranch { branch: "feature/x".into() };
    assert!(matches!(ask(&ws, &row, create, cx), Ok(GitReply::Done { .. })));
    assert_eq!(branch(), "feature/x");

    // Uncommitted work there is never stashed or carried for another device.
    std::fs::write(dir.join("wip.txt"), "wip\n").expect("wip");
    let err = ask(&ws, &row, switch("main"), cx).unwrap_err();
    assert!(err.message.contains("uncommitted"), "{err:?}");
    assert_eq!(branch(), "feature/x");
    std::fs::remove_file(dir.join("wip.txt")).expect("rm");

    // The agent works in the folder (its row says so): the checkout stays.
    f.store.lock().expect("store").set_thread_status(row.id, "running").expect("status");
    let row = f.store.lock().expect("store").thread(row.id).expect("read").expect("row");
    let err = ask(&ws, &row, switch("main"), cx).unwrap_err();
    assert!(err.message.contains("stop it"), "{err:?}");
    assert_eq!(branch(), "feature/x");
}
