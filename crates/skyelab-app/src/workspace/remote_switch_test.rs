//! Another device's branch switch (1.14), answered by this machine as its own picker would switch: a clean folder
//! switches, a new branch is made and checked out, and a dirty folder or a working agent refuses it, changing nothing.

use super::*;
use skyelab_protocol::{GitOp, GitReply};

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    // The allowlist only: an inherited GIT_DIR or GIT_WORK_TREE would point these at another repo.
    let out = std::process::Command::new("git")
        .env_clear()
        .envs(skyelab_core::env::inherited_agent_env(false))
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
    // A hidden untracked file the client never sees (as the Files tab and the count leave it out) holds nothing back.
    std::fs::write(dir.join(".notes"), "mine\n").expect("notes");
    assert!(matches!(ask(&ws, &row, switch("dev"), cx), Ok(GitReply::Done { .. })));
    assert_eq!(branch(), "dev");
    let create = GitOp::CreateBranch { branch: "feature/x".into() };
    assert!(matches!(ask(&ws, &row, create, cx), Ok(GitReply::Done { .. })));
    assert_eq!(branch(), "feature/x");

    // Uncommitted work there is never stashed or carried for another device, by a switch or a new branch.
    std::fs::write(dir.join("wip.txt"), "wip\n").expect("wip");
    let err = ask(&ws, &row, switch("main"), cx).unwrap_err();
    assert!(err.message.contains("uncommitted"), "{err:?}");
    let create = GitOp::CreateBranch { branch: "feature/y".into() };
    let err = ask(&ws, &row, create, cx).unwrap_err();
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

#[gpui::test]
fn another_threads_live_work_in_the_folder_or_a_failed_switch_says_nothing_of_its_files(
    cx: &mut TestAppContext,
) {
    setup(cx);
    let f = fixture(true);
    let dir = f.project_dir.clone();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join(".git/info/exclude"), ".fake*\n").expect("exclude");
    git(&dir, &["commit", "-q", "--allow-empty", "-m", "init"]);
    // `withenv` tracks a hidden `.env`; on `main` an ignored one of this machine's own sits there.
    git(&dir, &["switch", "-q", "-c", "withenv"]);
    std::fs::write(dir.join(".env"), "TRACKED=1\n").expect("env");
    git(&dir, &["add", ".env"]);
    git(&dir, &["commit", "-q", "-m", "env"]);
    git(&dir, &["switch", "-q", "main"]);
    let (row, ws, cx) = stopped_thread(&f, cx);
    std::fs::write(dir.join(".git/info/exclude"), ".fake*\n.env\n").expect("exclude");
    std::fs::write(dir.join(".env"), "SECRET=1\n").expect("env");

    let err = ask(&ws, &row, GitOp::Switch { branch: "withenv".into() }, cx).unwrap_err();
    assert!(!err.message.contains(".env"), "git's file list reached the client: {err:?}");
    assert_eq!(git(&dir, &["branch", "--show-current"]), "main");
    std::fs::remove_file(dir.join(".env")).expect("rm");

    // A thread of another project, added through a link to the same checkout, is mid-turn there: this one's switch
    // would move its checkout too.
    {
        let link = dir.parent().expect("parent").join("demo-link");
        std::os::unix::fs::symlink(&dir, &link).expect("link");
        let s = f.store.lock().expect("store");
        let project = s.create_project("demo-link", &link).expect("project");
        let other = skyelab_store::NewThread {
            project_id: project.id,
            title: "busy",
            cwd: &link,
            account_id: &row.account_id,
            status: "running",
        };
        s.create_thread(&other).expect("thread");
    }
    let err = ask(&ws, &row, GitOp::Switch { branch: "withenv".into() }, cx).unwrap_err();
    assert!(err.message.contains("stop it"), "{err:?}");
    assert_eq!(git(&dir, &["branch", "--show-current"]), "main");
}
