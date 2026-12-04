//! Protocol 1.12: changes, files and git on another machine (`git { at, op }`) and a remote new thread's worktree.

use serde_json::json;
use skyelab_protocol::{
    BranchInfo, Call, ChangedFile, DiffRow, DirEntry, DirListing, EntryKind, FileContent,
    FileStatus, GIT_SINCE_MINOR, GitAt, GitOp, GitReply, LineKind, MAX_DIFF_BYTES, MAX_DIR_ENTRIES,
    Reply, Request, TurnOptions, VERSION, WireChanges,
};

fn round_trip<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug>(
    v: &T,
) {
    let json = serde_json::to_string(v).expect("serializes");
    let back: T = serde_json::from_str(&json).expect("reads back");
    assert_eq!(&back, v);
}

#[test]
fn version_is_at_least_1_12() {
    const { assert!(VERSION.minor >= 12) };
    assert_eq!(GIT_SINCE_MINOR, 12);
}

#[test]
fn git_call_reads_as_documented() {
    let req = Request {
        id: 3,
        call: Call::Git {
            at: GitAt::Thread(7),
            op: GitOp::ReadFile {
                path: "src/main.rs".into(),
            },
        },
    };
    assert_eq!(
        serde_json::to_value(&req).unwrap(),
        json!({"id": 3, "method": "git", "params": {"at": {"thread": 7}, "op": {"op": "read_file", "path": "src/main.rs"}}})
    );
    round_trip(&req);
    let ops = [
        GitOp::Changes {
            ignore_whitespace: true,
        },
        GitOp::FileDiff {
            path: "a".into(),
            ignore_whitespace: false,
        },
        GitOp::ListDir { path: "".into() },
        GitOp::Branch,
        GitOp::Commit {
            message: "m".into(),
            paths: vec!["a".into()],
            tree: "a".repeat(40),
        },
        GitOp::Push,
        GitOp::Pull,
        GitOp::CreatePr {
            title: "t".into(),
            body: "b".into(),
        },
    ];
    for op in ops {
        round_trip(&Call::Git {
            at: GitAt::Project(2),
            op,
        });
    }
}

#[test]
fn reads_and_writes_split_as_the_scopes_need() {
    assert!(GitOp::Branch.reads());
    assert!(GitOp::ListDir { path: "".into() }.reads());
    assert!(!GitOp::Push.reads());
    assert!(
        !GitOp::CreatePr {
            title: "t".into(),
            body: "".into()
        }
        .reads()
    );
}

#[test]
fn out_of_bounds_values_are_refused_before_anything_runs() {
    let commit = |message: &str, tree: &str| GitOp::Commit {
        message: message.into(),
        paths: vec![],
        tree: tree.into(),
    };
    assert!(commit("fix", &"0".repeat(40)).bad().is_none());
    assert!(commit("  ", &"0".repeat(40)).bad().is_some());
    assert!(commit("fix", "HEAD").bad().is_some(), "only an object id");
    assert!(commit("fix", "--all").bad().is_some());
    let long = GitOp::ReadFile {
        path: "a".repeat(5000),
    };
    assert!(long.bad().is_some());
    let nul = GitOp::ListDir {
        path: "a\0b".into(),
    };
    assert!(nul.bad().is_some());
    let pr = GitOp::CreatePr {
        title: "".into(),
        body: "b".into(),
    };
    assert!(pr.bad().is_some());
}

#[test]
fn replies_round_trip() {
    let changes = WireChanges {
        files: vec![ChangedFile {
            path: "a.rs".into(),
            old_path: Some("b.rs".into()),
            status: FileStatus::Renamed,
            binary: false,
        }],
        rows: vec![
            DiffRow::File { file: 0 },
            DiffRow::Hunk {
                header: "@@ -1 +1 @@".into(),
            },
            DiffRow::Line {
                old: Some(1),
                new: None,
                kind: LineKind::Removed,
                text: "x".into(),
            },
            DiffRow::Note {
                text: "Binary file".into(),
            },
            DiffRow::TooLarge { lines: 9 },
        ],
        tree: Some("f".repeat(40)),
        uncommitted: 1,
        pending: vec!["a.rs".into(), "b.rs".into()],
        untracked: vec![],
        thread_paths: Some(vec!["a.rs".into()]),
    };
    for reply in [
        GitReply::Changes(changes),
        GitReply::Dir(DirListing {
            entries: vec![DirEntry {
                name: "src".into(),
                kind: EntryKind::Dir,
            }],
            truncated: false,
        }),
        GitReply::File(FileContent::Text("hi".into())),
        GitReply::File(FileContent::Binary),
        GitReply::File(FileContent::TooLarge(9)),
        GitReply::Branch(BranchInfo {
            branch: Some("main".into()),
            ahead_behind: Some((1, 2)),
            repo: true,
            changed: Some(3),
        }),
        GitReply::Done {
            note: "Pushed".into(),
        },
        GitReply::PrOpened {
            url: "https://github.com/o/r/pull/1".into(),
        },
    ] {
        round_trip(&Reply::Git(Box::new(reply)));
    }
}

#[test]
fn a_huge_diff_is_cut_per_file() {
    let big = "x".repeat(MAX_DIFF_BYTES / 2 + 1);
    let line = |t: &str| DiffRow::Line {
        old: None,
        new: Some(1),
        kind: LineKind::Added,
        text: t.into(),
    };
    let file = |path: &str| ChangedFile {
        path: path.into(),
        old_path: None,
        status: FileStatus::Added,
        binary: false,
    };
    let c = WireChanges {
        files: vec![file("a"), file("b")],
        rows: vec![
            DiffRow::File { file: 0 },
            line(&big),
            line(&big),
            line("tail"),
            DiffRow::File { file: 1 },
            line("small"),
        ],
        ..Default::default()
    }
    .bounded();
    assert_eq!(
        c.rows,
        vec![
            DiffRow::File { file: 0 },
            line(&big),
            DiffRow::TooLarge { lines: 2 },
            // Every file keeps its header; once the budget is spent, later files' lines are cut too.
            DiffRow::File { file: 1 },
            DiffRow::TooLarge { lines: 1 },
        ]
    );
    assert!(c.consistent());
    let bad = WireChanges {
        rows: vec![DiffRow::File { file: 3 }],
        ..Default::default()
    };
    assert!(!bad.consistent());
}

#[test]
fn a_listing_drops_names_that_could_not_be_asked_for_again() {
    let e = |name: &str| DirEntry {
        name: name.into(),
        kind: EntryKind::File,
    };
    let l = DirListing {
        entries: vec![e("ok.rs"), e(".."), e("a/b"), e("bad\u{202e}name"), e("")],
        truncated: false,
    }
    .bounded();
    assert_eq!(l.entries, vec![e("ok.rs")]);
    assert!(l.truncated);
    let many = DirListing {
        entries: (0..MAX_DIR_ENTRIES + 5)
            .map(|i| e(&format!("f{i}")))
            .collect(),
        truncated: false,
    }
    .bounded();
    assert_eq!(many.entries.len(), MAX_DIR_ENTRIES);
    assert!(many.truncated);
}

#[test]
fn the_worktree_choice_rides_on_turn_options() {
    let o = TurnOptions {
        worktree: true,
        ..Default::default()
    };
    assert!(!o.is_empty(), "a 1.11 machine must never get it");
    assert_eq!(serde_json::to_value(&o).unwrap(), json!({"worktree": true}));
    assert!(TurnOptions::default().is_empty());
}

#[test]
fn retain_files_drops_a_file_with_its_rows_and_paths() {
    let file = |path: &str, old: Option<&str>| ChangedFile {
        path: path.into(),
        old_path: old.map(Into::into),
        status: FileStatus::Modified,
        binary: false,
    };
    let note = |t: &str| DiffRow::Note { text: t.into() };
    let c = WireChanges {
        files: vec![
            file(".env", None),
            file("a.rs", None),
            file("b.rs", Some(".old")),
        ],
        rows: vec![
            DiffRow::File { file: 0 },
            note("secret"),
            DiffRow::File { file: 1 },
            note("a"),
            DiffRow::File { file: 2 },
            note("b"),
        ],
        uncommitted: 3,
        pending: vec![".env".into(), "a.rs".into(), "b.rs".into()],
        untracked: vec![".env".into()],
        thread_paths: Some(vec![".env".into(), "a.rs".into()]),
        ..Default::default()
    }
    .retain_files(|p| !p.starts_with('.'));
    assert_eq!(c.files, vec![file("a.rs", None)]);
    assert_eq!(c.rows, vec![DiffRow::File { file: 0 }, note("a")]);
    assert_eq!(c.pending, vec!["a.rs", "b.rs"]);
    assert!(c.untracked.is_empty());
    assert_eq!(c.thread_paths, Some(vec!["a.rs".to_owned()]));
    assert_eq!(c.uncommitted, 1, "never more than the files still shown");
    assert!(c.consistent());
}
