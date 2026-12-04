//! `git` 1.14: the `@` menu's file list, the Files tab's statuses and the branch list are answered here, by the same
//! folder rule as the Files tab (nothing hidden, denied, outside or behind a link out); a switch or a new branch reaches
//! the app with the checked folder, and needs Run threads only.

mod common;
mod git_rig;

use git_rig::*;
use skyelab_core::DeviceScope;
use skyelab_protocol::{ErrorCode, GitAt, GitOp, GitReply};

fn git(dir: &std::path::Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .env_clear()
        .envs(skyelab_core::env::inherited_agent_env(false))
        .args(["-c", "user.name=t", "-c", "user.email=t@example.test"])
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git")
        .success();
    assert!(ok, "git {args:?}");
}

fn app(rig: &Rig) -> std::path::PathBuf {
    std::fs::canonicalize(rig.home.path().join("code/app")).expect("app")
}

#[test]
fn files_lists_the_folder_without_hidden_or_linked_out_paths() {
    let rig = rig(&BOTH);
    let app = app(&rig);
    std::fs::write(app.join("src/lib.rs"), "\n").expect("lib");
    let Ok(GitReply::Files(files)) = ask(&rig, GitAt::Thread(rig.thread), GitOp::Files) else {
        panic!("files")
    };
    assert!(files.contains(&"README.md".to_owned()), "{files:?}");
    assert!(files.contains(&"src/lib.rs".to_owned()), "{files:?}");
    assert!(
        !files.iter().any(|f| f.starts_with('.') || f.contains("/.")),
        "{files:?}"
    );
    assert!(
        !files.iter().any(|f| f == "key" || f.starts_with("out")),
        "{files:?}"
    );
    // Named from the thread's own folder, below the repo's root.
    let Ok(GitReply::Files(sub)) = ask(&rig, GitAt::Thread(rig.sub), GitOp::Files) else {
        panic!("files")
    };
    assert!(sub.contains(&"lib.rs".to_owned()), "{sub:?}");
    assert!(!sub.iter().any(|f| f.contains("README")), "{sub:?}");
    // A project's files before a thread exists, and nothing from a folder outside every root.
    assert!(matches!(
        ask(&rig, GitAt::Project(rig.project), GitOp::Files),
        Ok(GitReply::Files(_))
    ));
    assert!(ask(&rig, GitAt::Thread(rig.outside), GitOp::Files).is_err());
    assert!(
        rig.seen.lock().expect("seen").is_empty(),
        "answered here, never by the app"
    );
}

#[test]
fn status_marks_changed_files_by_the_diffs_folder_rule() {
    let rig = rig(&BOTH);
    let app = app(&rig);
    git(&app, &["add", "README.md"]);
    git(&app, &["commit", "-q", "-m", "init"]);
    std::fs::write(app.join("README.md"), "changed\n").expect("readme");
    std::fs::write(app.join("src/new.rs"), "\n").expect("new");
    let Ok(GitReply::Status(files)) = ask(&rig, GitAt::Thread(rig.thread), GitOp::Status) else {
        panic!("status")
    };
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert!(
        paths.contains(&"README.md") && paths.contains(&"src/new.rs"),
        "{paths:?}"
    );
    assert!(
        !paths.iter().any(|p| p.starts_with('.') || p.contains("/.")),
        "{paths:?}"
    );
    assert!(
        !paths.iter().any(|p| *p == "key" || *p == "out"),
        "{paths:?}"
    );
    // The thread in `src`: only what is in its folder, named from there (the Files tree's names).
    let Ok(GitReply::Status(sub)) = ask(&rig, GitAt::Thread(rig.sub), GitOp::Status) else {
        panic!("status")
    };
    let sub: Vec<&str> = sub.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(sub, ["blob.bin", "new.rs"]);
}

#[test]
fn branches_are_listed_here_and_switching_goes_to_the_app() {
    let rig = rig(&BOTH);
    let app = app(&rig);
    git(&app, &["add", "README.md"]);
    git(&app, &["commit", "-q", "-m", "init"]);
    git(&app, &["branch", "dev"]);
    let Ok(GitReply::Branches(b)) = ask(&rig, GitAt::Thread(rig.thread), GitOp::Branches) else {
        panic!("branches")
    };
    assert!(b.local.contains(&"dev".to_owned()), "{b:?}");
    assert!(b.current.is_some());
    let switch = GitOp::Switch {
        branch: "dev".into(),
    };
    assert!(ask(&rig, GitAt::Thread(rig.thread), switch.clone()).is_ok());
    let seen = rig.seen.lock().expect("seen").clone();
    assert_eq!(seen.len(), 1, "only the switch reached the app");
    assert_eq!((seen[0].0, &seen[0].2), (Some(rig.thread), &switch));
    // A switch acts on a thread, never on a project's folder.
    let err = ask(&rig, GitAt::Project(rig.project), switch).unwrap_err();
    assert_eq!(err.code, ErrorCode::BadRequest);
    let bad = GitOp::CreateBranch {
        branch: "a\nb".into(),
    };
    assert_eq!(
        ask(&rig, GitAt::Thread(rig.thread), bad).unwrap_err().code,
        ErrorCode::BadRequest
    );
}

#[test]
fn reads_need_browse_and_run_threads_and_a_switch_needs_run_threads() {
    let rig = rig(&[DeviceScope::OperateThreads]);
    for op in [GitOp::Files, GitOp::Status, GitOp::Branches] {
        let err = ask(&rig, GitAt::Thread(rig.thread), op).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotPermitted);
    }
    let switch = GitOp::Switch {
        branch: "dev".into(),
    };
    assert!(ask(&rig, GitAt::Thread(rig.thread), switch.clone()).is_ok());
    let rig = self::rig(&[DeviceScope::BrowseFolders]);
    for op in [
        GitOp::Files,
        switch,
        GitOp::CreateBranch { branch: "x".into() },
    ] {
        let err = ask(&rig, GitAt::Thread(rig.thread), op).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotPermitted);
    }
    assert!(rig.seen.lock().expect("seen").is_empty());
    let _ = (&rig.store, &rig.daemon);
}
