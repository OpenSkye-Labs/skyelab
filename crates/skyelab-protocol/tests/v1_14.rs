//! Protocol 1.14: the `@` menu's files, the Files tab's marks and the footer's branch picker on another machine.

use serde_json::json;
use skyelab_protocol::{
    BranchList, GIT_MORE_SINCE_MINOR, GitOp, GitReply, MAX_BRANCH_NAME, MAX_BRANCHES,
    MAX_LISTED_FILES, VERSION, bounded_paths,
};

#[test]
fn version_carries_the_new_git_ops() {
    assert_eq!(GIT_MORE_SINCE_MINOR, 14);
    const { assert!(VERSION.minor >= GIT_MORE_SINCE_MINOR) };
}

#[test]
fn new_ops_round_trip_and_are_marked_new() {
    let ops = [
        (GitOp::Files, json!({"op": "files"})),
        (GitOp::Status, json!({"op": "status"})),
        (GitOp::Branches, json!({"op": "branches"})),
        (
            GitOp::Switch {
                branch: "dev".into(),
            },
            json!({"op": "switch", "branch": "dev"}),
        ),
        (
            GitOp::CreateBranch { branch: "x".into() },
            json!({"op": "create_branch", "branch": "x"}),
        ),
    ];
    for (op, wire) in ops {
        assert_eq!(serde_json::to_value(&op).unwrap(), wire);
        assert_eq!(serde_json::from_value::<GitOp>(wire).unwrap(), op);
        assert!(op.since_1_14(), "{op:?}");
    }
    assert!(!GitOp::Branch.since_1_14());
    assert!(GitOp::Files.reads() && GitOp::Status.reads() && GitOp::Branches.reads());
    assert!(!GitOp::Switch { branch: "a".into() }.reads());
    assert!(!GitOp::CreateBranch { branch: "a".into() }.reads());
}

#[test]
fn branch_names_are_bounded_before_anything_runs() {
    for bad in ["", "  ", "a\nb", "a\0b", &"b".repeat(MAX_BRANCH_NAME + 1)] {
        let op = GitOp::Switch { branch: bad.into() };
        assert!(op.bad().is_some(), "{bad:?} accepted");
        let op = GitOp::CreateBranch { branch: bad.into() };
        assert!(op.bad().is_some(), "{bad:?} accepted");
    }
    assert!(
        GitOp::Switch {
            branch: "feature/x".into()
        }
        .bad()
        .is_none()
    );
}

#[test]
fn a_client_keeps_only_plain_paths_and_bounded_branches() {
    let paths = vec![
        "src/main.rs".into(),
        "/etc/passwd".into(),
        "../up".into(),
        "a/../b".into(),
        "a//b".into(),
        "ok\u{7}".into(),
        String::new(),
    ];
    assert_eq!(bounded_paths(paths), ["src/main.rs"]);
    let many = (0..MAX_LISTED_FILES + 5).map(|i| format!("f{i}")).collect();
    assert_eq!(bounded_paths(many).len(), MAX_LISTED_FILES);
    let list = BranchList {
        current: Some("m\u{202e}ain".into()),
        local: (0..MAX_BRANCHES + 3).map(|i| format!("b{i}")).collect(),
        elsewhere: vec![],
    }
    .bounded();
    assert_eq!(list.local.len(), MAX_BRANCHES);
    assert_ne!(
        list.current.as_deref(),
        Some("m\u{202e}ain"),
        "hidden characters shown"
    );
    let reply = GitReply::Branches(list);
    let back: GitReply = serde_json::from_str(&serde_json::to_string(&reply).unwrap()).unwrap();
    assert_eq!(back, reply);
}
