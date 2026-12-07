use super::*;
use crate::workspace::turn_files::FileStat;
use serde_json::json;

fn root(name: &str) -> PathBuf {
    PathBuf::from(format!("/r/{name}"))
}

#[test]
fn a_turn_is_shared_only_while_another_runs_in_the_same_repo() {
    let mut list = Vec::new();
    start_in(&mut list, "a", root("one"));
    start_in(&mut list, "w", root("worktree")); // another worktree: its own root
    edited_in(&mut list, "w", vec![PathBuf::from("/r/worktree/x")]);
    assert_eq!(ended_in(&mut list, "w"), None);
    start_in(&mut list, "b", root("one"));
    edited_in(&mut list, "b", vec![PathBuf::from("/r/one/b.rs")]);
    edited_in(&mut list, "a", vec![PathBuf::from("/r/one/a.rs")]);
    // b's own edit isn't one of its others.
    assert_eq!(
        ended_in(&mut list, "b"),
        Some(vec![PathBuf::from("/r/one/a.rs")])
    );
    // b ended, but a ran alongside it: still shared, with b's edit.
    assert_eq!(
        ended_in(&mut list, "a"),
        Some(vec![PathBuf::from("/r/one/b.rs")])
    );
    // Alone now.
    start_in(&mut list, "a", root("one"));
    assert_eq!(ended_in(&mut list, "a"), None);
}

#[test]
fn edits_before_a_turn_starts_are_not_its_others() {
    let mut list = Vec::new();
    start_in(&mut list, "b", root("one"));
    edited_in(&mut list, "b", vec![PathBuf::from("/r/one/early.rs")]);
    start_in(&mut list, "a", root("one"));
    edited_in(&mut list, "b", vec![PathBuf::from("/r/one/late.rs")]);
    assert_eq!(
        ended_in(&mut list, "a"),
        Some(vec![PathBuf::from("/r/one/late.rs")])
    );
}

fn tool(name: &str, raw: serde_json::Value) -> Item {
    Item::Tool(skyelab_agent::timeline::ToolItem {
        id: name.into(),
        name: name.into(),
        input: String::new(),
        raw,
        result: None,
        is_error: false,
        edit_start: None,
    })
}

fn done() -> Item {
    Item::Done {
        is_error: false,
        duration_ms: 0,
        cost_usd: 0.0,
        total_usd: 0.0,
        usage: None,
        at_ms: None,
        error: None,
        copied: false,
    }
}

#[test]
fn own_paths_come_from_edit_tools_by_turn() {
    let items = [
        tool("Edit", json!({"file_path": "/w/a.rs"})),
        tool("Bash", json!({"command": "touch /w/made.rs"})),
        tool("Write", json!({"file_path": "/w/a.rs"})),
        done(),
        tool("apply_patch", json!({"files": ["b.rs", "c.rs"]})),
        done(),
    ];
    assert_eq!(
        own_paths(&items),
        vec![
            vec!["/w/a.rs".to_owned()],
            vec!["b.rs".into(), "c.rs".into()],
            vec![]
        ]
    );
}

#[test]
fn rel_reads_absolute_relative_and_dotted_paths() {
    let tmp = tempfile::tempdir().expect("tmp");
    let root = std::fs::canonicalize(tmp.path()).expect("canon");
    std::fs::create_dir(root.join("sub")).expect("sub");
    let sub = root.join("sub");
    assert_eq!(rel(&root, &sub, "x.rs").as_deref(), Some("sub/x.rs"));
    assert_eq!(rel(&root, &sub, "../y.rs").as_deref(), Some("y.rs"));
    let abs = root.join("sub/z.rs");
    assert_eq!(
        rel(&root, &sub, &abs.to_string_lossy()).as_deref(),
        Some("sub/z.rs")
    );
    assert_eq!(rel(&root, &sub, "/elsewhere/q.rs"), None);
}

fn stat(rel: &str, added: usize) -> FileStat {
    FileStat {
        path: PathBuf::from("/w").join(rel),
        rel: rel.into(),
        added,
        removed: 0,
        note: None,
    }
}

#[test]
fn a_shared_turn_keeps_its_own_files_and_flags_common_ones() {
    let shared = Shared {
        own: ["a.rs", "both.rs"].map(String::from).into(),
        others: ["b.rs", "both.rs"].map(String::from).into(),
    };
    let (kept, hidden) = filter(
        vec![
            stat("a.rs", 2),
            stat("b.rs", 3),
            stat("both.rs", 4),
            stat("bash.rs", 1),
        ],
        &shared,
    );
    assert_eq!(hidden, 2);
    assert_eq!(kept.len(), 2);
    assert_eq!(
        (kept[0].rel.as_str(), kept[0].added, kept[0].note),
        ("a.rs", 2, None)
    );
    assert_eq!(
        (kept[1].rel.as_str(), kept[1].added, kept[1].note),
        ("both.rs", 0, Some(ALSO_EDITED))
    );
}

#[test]
fn a_thread_in_a_subfolder_shares_the_repo_and_a_worktree_does_not() {
    let tmp = tempfile::tempdir().expect("tmp");
    // Plain path: git can't take Windows' `\\?\` form that canonicalize returns.
    let repo =
        skyelab_core::files::without_verbatim(&std::fs::canonicalize(tmp.path()).expect("canon"))
            .join("repo");
    std::fs::create_dir_all(repo.join("api")).expect("api");
    let git = |dir: &Path, args: &[&str]| {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .expect("git");
        assert!(ok.success(), "git {args:?}");
    };
    git(&repo, &["init", "-q", "-b", "main"]);
    git(
        &repo,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "i",
        ],
    );
    let wt = repo.with_file_name("wt");
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "side", &wt.to_string_lossy()],
    );
    started(&repo, "root-1");
    started(&wt, "wt-1");
    assert_eq!(ended("wt-1"), None, "another worktree is its own repo");
    started(&repo.join("api"), "api-1");
    assert!(ended("api-1").is_some(), "a subfolder shares the repo");
    assert!(ended("root-1").is_some());
}

#[cfg(unix)] // std::os::unix symlink
#[test]
fn rel_never_follows_a_link_the_agent_names() {
    let tmp = tempfile::tempdir().expect("tmp");
    let root = std::fs::canonicalize(tmp.path()).expect("canon");
    let outside = tempfile::tempdir().expect("outside");
    std::os::unix::fs::symlink(outside.path(), root.join("link")).expect("link");
    // Read as text: a link inside the repo stays a path inside it, never resolved to where it points.
    assert_eq!(rel(&root, &root, "link/x.rs").as_deref(), Some("link/x.rs"));
}

/// Review on #346: a turn start waits while a rewind holds its repo (the claim check through the last write), and a
/// rewind is refused while a turn runs there.
#[test]
fn a_turn_start_waits_for_a_rewind_holding_its_repo() {
    let held = hold_root(root("rewound")).expect("free");
    assert!(hold_root(root("rewound")).is_err(), "TWO_REWINDS_AT_ONCE");
    let start = std::thread::spawn(|| start_when_free("t", root("rewound")));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(
        !running().iter().any(|r| r.key == "t"),
        "TURN_STARTED_DURING_REWIND"
    );
    drop(held);
    start.join().expect("started");
    assert!(running().iter().any(|r| r.key == "t"), "started once free");
    assert!(
        hold_root(root("rewound")).is_err(),
        "REWIND_WHILE_A_TURN_RUNS"
    );
    ended("t");
    drop(hold_root(root("rewound")).expect("free again"));
}

#[test]
fn settle_waits_for_a_stopped_turns_own_end_and_gives_up_on_a_running_one() {
    start_in(&mut running(), "settle-a", root("settle"));
    // Still running past the limit: it says so instead of hanging.
    assert!(!settle("settle-a", std::time::Duration::from_millis(50)));
    // Its end is counted a moment later, as `after_turn` does off the UI thread.
    let ender = std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        ended_in(&mut running(), "settle-a");
    });
    assert!(
        settle("settle-a", std::time::Duration::from_secs(5)),
        "SETTLE_GAVE_UP"
    );
    ender.join().expect("ender");
    assert!(settle("not-running", std::time::Duration::ZERO));
}
