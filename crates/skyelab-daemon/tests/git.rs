//! `git { at, op }` (1.12): each op's scopes, the folder from this machine's store checked by R5's reach, and the
//! Files reads answered here without hidden, denied or outside paths. The rest reaches the app with the checked folder.

mod common;
mod git_rig;

use git_rig::*;
use skyelab_core::DeviceScope;
use skyelab_protocol::{DirEntry, EntryKind, ErrorCode, FileContent, GitAt, GitOp, GitReply};

fn list(path: &str) -> GitOp {
    GitOp::ListDir { path: path.into() }
}

fn read(path: &str) -> GitOp {
    GitOp::ReadFile { path: path.into() }
}

#[test]
fn reads_need_browse_and_run_threads_and_writes_need_run_threads() {
    let rig = rig(&[DeviceScope::OperateThreads]);
    let err = ask(&rig, GitAt::Thread(rig.thread), list("")).unwrap_err();
    assert_eq!(err.code, ErrorCode::NotPermitted);
    assert!(err.message.contains("Browse folders"), "{}", err.message);
    assert!(ask(&rig, GitAt::Thread(rig.thread), GitOp::Push).is_ok());

    let rig = self::rig(&[DeviceScope::BrowseFolders]);
    let err = ask(&rig, GitAt::Thread(rig.thread), GitOp::Branch).unwrap_err();
    assert_eq!(
        err.code,
        ErrorCode::NotPermitted,
        "browse alone never reads"
    );
    let err = ask(&rig, GitAt::Thread(rig.thread), GitOp::Pull).unwrap_err();
    assert_eq!(err.code, ErrorCode::NotPermitted);
    assert!(
        rig.seen.lock().unwrap().is_empty(),
        "nothing reached the app"
    );
}

#[test]
fn a_listing_leaves_out_hidden_entries_and_reads_stay_in_the_folder() {
    let rig = rig(&BOTH);
    let at = GitAt::Thread(rig.thread);
    let Ok(GitReply::Dir(l)) = ask(&rig, at, list("")) else {
        panic!("listing")
    };
    let names: Vec<&str> = l.entries.iter().map(|e| e.name.as_str()).collect();
    assert!(
        names.contains(&"README.md") && names.contains(&"src"),
        "{names:?}"
    );
    assert!(!names.iter().any(|n| n.starts_with('.')), "{names:?}");
    assert!(l.entries.contains(&DirEntry {
        name: "src".into(),
        kind: EntryKind::Dir
    }));
    assert_eq!(
        ask(&rig, at, read("README.md")).unwrap(),
        GitReply::File(FileContent::Text("hello\n".into()))
    );
    assert_eq!(
        ask(&rig, at, read("src/blob.bin")).unwrap(),
        GitReply::File(FileContent::Binary)
    );
    for hidden in [".git/config", ".env", "src/../.env"] {
        let err = ask(&rig, at, read(hidden)).unwrap_err();
        assert!(
            matches!(err.code, ErrorCode::NotPermitted | ErrorCode::BadRequest),
            "{hidden}: {err:?}"
        );
    }
    assert_eq!(
        ask(&rig, at, list(".git")).unwrap_err().code,
        ErrorCode::NotPermitted
    );
    assert_eq!(
        ask(&rig, at, read("../../private.txt")).unwrap_err().code,
        ErrorCode::BadRequest
    );
    // Absolute paths are read inside the folder, never as themselves.
    assert!(
        ask(
            &rig,
            at,
            read(&rig.home.path().join("private.txt").display().to_string())
        )
        .is_err()
    );
    #[cfg(unix)]
    {
        assert!(
            ask(&rig, at, read("key")).is_err(),
            "a link to a hidden file"
        );
        assert!(
            ask(&rig, at, list("out")).is_err(),
            "a link out of the folder"
        );
    }
    assert!(
        rig.seen.lock().unwrap().is_empty(),
        "files never reach the app"
    );
}

#[test]
fn a_folder_outside_the_roots_is_refused_before_anything_runs() {
    let rig = rig(&BOTH);
    for op in [
        list(""),
        GitOp::Changes {
            ignore_whitespace: false,
        },
        GitOp::Push,
    ] {
        let err = ask(&rig, GitAt::Thread(rig.outside), op).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotPermitted);
    }
    assert_eq!(
        ask(&rig, GitAt::Thread(999), GitOp::Branch)
            .unwrap_err()
            .code,
        ErrorCode::NotFound
    );
    assert!(rig.seen.lock().unwrap().is_empty());
}

#[test]
fn the_app_gets_the_checked_folder_and_writes_need_a_thread() {
    let rig = rig(&BOTH);
    let app = std::fs::canonicalize(rig.home.path().join("code/app")).unwrap();
    ask(
        &rig,
        GitAt::Thread(rig.thread),
        GitOp::Changes {
            ignore_whitespace: true,
        },
    )
    .unwrap();
    ask(&rig, GitAt::Project(rig.project), GitOp::Branch).unwrap();
    let err = ask(&rig, GitAt::Project(rig.project), GitOp::Push).unwrap_err();
    assert_eq!(err.code, ErrorCode::BadRequest);
    let bad = GitOp::Commit {
        message: "m".into(),
        paths: vec![],
        tree: "--all".into(),
    };
    assert_eq!(
        ask(&rig, GitAt::Thread(rig.thread), bad).unwrap_err().code,
        ErrorCode::BadRequest
    );
    let seen = rig.seen.lock().unwrap().clone();
    assert_eq!(
        seen,
        vec![
            (
                Some(rig.thread),
                app.clone(),
                GitOp::Changes {
                    ignore_whitespace: true
                }
            ),
            (None, app, GitOp::Branch),
        ]
    );
}

#[test]
fn a_diff_and_a_commit_keep_to_the_folder_and_leave_hidden_files_out() {
    let rig = rig(&BOTH);
    let at = GitAt::Thread(rig.sub);
    let Ok(GitReply::Changes(c)) = ask(
        &rig,
        at,
        GitOp::Changes {
            ignore_whitespace: false,
        },
    ) else {
        panic!("changes")
    };
    let paths: Vec<&str> = c.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        ["src/main.rs"],
        "outside the folder and hidden files are dropped"
    );
    assert_eq!(c.pending, ["src/main.rs"]);
    assert!(c.consistent());
    let commit = |paths: &[&str]| GitOp::Commit {
        message: "m".into(),
        paths: paths.iter().map(|p| (*p).to_owned()).collect(),
        tree: "a".repeat(40),
    };
    for refused in [
        &[][..],
        &["README.md"],
        &["src/.env"],
        &["src/main.rs", "src/.env"],
    ] {
        let err = ask(&rig, at, commit(refused)).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotPermitted, "{refused:?}");
    }
    assert_eq!(
        ask(&rig, at, commit(&["src/main.rs"])).unwrap(),
        GitReply::Done { note: "ran".into() }
    );
}

#[test]
fn a_thread_in_its_own_project_worktree_is_reachable() {
    let rig = rig(&BOTH);
    let app = rig.home.path().join("code/app");
    let wt = app.join(".skyelab/worktrees/fix-1");
    std::fs::create_dir_all(&wt).expect("worktree");
    std::fs::write(wt.join("README.md"), "hi\n").expect("readme");
    std::fs::write(wt.join(".git"), "gitdir: elsewhere\n").expect("git file");
    // A thread whose folder is that worktree: only its row's worktree path lets it through.
    let id = rig
        .store
        .lock()
        .expect("store")
        .create_thread(&skyelab_store::NewThread {
            project_id: rig.project,
            title: "wt",
            cwd: &wt,
            account_id: "work",
            status: "idle",
        })
        .expect("thread")
        .id;
    assert_eq!(
        ask(&rig, GitAt::Thread(id), read("README.md"))
            .unwrap_err()
            .code,
        ErrorCode::NotPermitted
    );
    let store = rig.store.lock().expect("store");
    store
        .set_thread_worktree(id, Some(&wt), Some("skyelab/fix-1"))
        .expect("worktree row");
    drop(store);
    assert_eq!(
        ask(&rig, GitAt::Thread(id), read("README.md")).unwrap(),
        GitReply::File(FileContent::Text("hi\n".into()))
    );
}

/// A `.git` folder the agent made in the thread's folder isn't a repo to git: git's own root (above it) is what the
/// files are named from, so a file outside the folder is still left out.
#[test]
fn a_fake_git_folder_never_moves_the_repo_root() {
    let rig = rig(&BOTH);
    std::fs::create_dir_all(rig.home.path().join("code/app/src/.git")).expect("fake .git");
    let at = GitAt::Thread(rig.sub);
    let Ok(GitReply::Changes(c)) = ask(
        &rig,
        at,
        GitOp::Changes {
            ignore_whitespace: false,
        },
    ) else {
        panic!("changes")
    };
    let paths: Vec<&str> = c.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["src/main.rs"]);
    let commit = GitOp::Commit {
        message: "m".into(),
        paths: vec!["README.md".into()],
        tree: "a".repeat(40),
    };
    assert_eq!(
        ask(&rig, at, commit).unwrap_err().code,
        ErrorCode::NotPermitted
    );
}

/// A link inside the folder that leads outside it, or into a hidden or denied folder, is never listed, shown in a
/// diff or committed, and a path that isn't plain names is refused (QA, R6).
#[cfg(unix)]
#[test]
fn links_out_of_the_folder_are_never_listed_diffed_or_committed() {
    let rig = rig(&BOTH);
    let at = GitAt::Thread(rig.thread);
    let Ok(GitReply::Dir(l)) = ask(&rig, at, list("")) else {
        panic!("listing")
    };
    let names: Vec<&str> = l.entries.iter().map(|e| e.name.as_str()).collect();
    assert!(
        !names.contains(&"key") && !names.contains(&"out"),
        "{names:?}"
    );
    let Ok(GitReply::Changes(c)) = ask(
        &rig,
        at,
        GitOp::Changes {
            ignore_whitespace: false,
        },
    ) else {
        panic!("changes")
    };
    let paths: Vec<&str> = c.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["src/main.rs", "README.md"]);
    let commit = |path: &str| GitOp::Commit {
        message: "m".into(),
        paths: vec![path.into()],
        tree: "a".repeat(40),
    };
    for refused in [
        "key",
        "out",
        "src/../README.md",
        "/etc/passwd",
        "./README.md",
    ] {
        assert_eq!(
            ask(&rig, at, commit(refused)).unwrap_err().code,
            ErrorCode::NotPermitted,
            "{refused}"
        );
    }
    assert!(ask(&rig, at, commit("README.md")).is_ok());
}

/// Another spelling of a denied folder (`library` for `~/Library`) is the same folder on macOS and Windows: refused.
#[test]
fn a_denied_folder_in_another_case_is_refused() {
    let rig = rig(&BOTH);
    let home = std::fs::canonicalize(rig.home.path()).expect("home");
    std::fs::create_dir_all(home.join("Library/Application Support/skyelab-dev")).expect("library");
    let id = rig
        .store
        .lock()
        .expect("store")
        .create_thread(&skyelab_store::NewThread {
            project_id: rig.project,
            title: "home",
            cwd: &home,
            account_id: "work",
            status: "idle",
        })
        .expect("thread")
        .id;
    for path in [
        "Library",
        "library/Application Support",
        "LIBRARY/Application Support/skyelab-dev",
    ] {
        let got = ask(&rig, GitAt::Thread(id), list(path));
        assert!(got.is_err(), "{path}: {got:?}");
        if cfg!(any(target_os = "macos", windows)) {
            assert_eq!(got.unwrap_err().code, ErrorCode::NotPermitted, "{path}");
        }
    }
}

/// The footer's changed count is the diff's: only files in the folder, not hidden or denied, not links out (QA, R6).
#[cfg(unix)]
#[test]
fn the_changed_count_counts_what_the_diff_shows() {
    let rig = rig(&BOTH);
    let changed = |id| match ask(&rig, GitAt::Thread(id), GitOp::Branch) {
        Ok(GitReply::Branch(b)) => b.changed,
        other => panic!("{other:?}"),
    };
    // Untracked in the repo: README.md and src/blob.bin count; .env (hidden) and the links key and out don't.
    assert_eq!(changed(rig.thread), Some(2));
    assert_eq!(changed(rig.sub), Some(1), "only src/blob.bin is in src");
    // A hidden file renamed to a shown name isn't counted: the diff leaves that rename out too.
    let app = rig.home.path().join("code/app");
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(&app)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@e",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .status()
            .expect("git");
        assert!(ok.success(), "git {args:?}");
    };
    git(&["add", ".env"]);
    git(&["commit", "-q", "-m", "env"]);
    git(&["mv", ".env", "env.txt"]);
    assert_eq!(
        changed(rig.thread),
        Some(2),
        "the rename from .env isn't counted"
    );
}
