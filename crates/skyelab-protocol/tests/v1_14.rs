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
    // A name is the branch's identity: one that can't be shown as it is is dropped, never cleaned into another
    // branch's name (a switch would then name the wrong one).
    assert_eq!(
        list.current, None,
        "a hidden character is never cleaned into a name"
    );
    let long = format!("{}/{}", "é".repeat(100), "é".repeat(100));
    let names = BranchList {
        current: Some("main".into()),
        local: vec![
            "main".into(),
            "topic/\u{200b}fix".into(),
            "topic/fix".into(),
            long,
        ],
        elsewhere: vec!["topic/\u{200b}fix".into()],
    }
    .bounded();
    assert_eq!(names.local, ["main", "topic/fix"]);
    assert!(names.elsewhere.is_empty());
    assert_eq!(names.current.as_deref(), Some("main"));
    let reply = GitReply::Branches(list);
    let back: GitReply = serde_json::from_str(&serde_json::to_string(&reply).unwrap()).unwrap();
    assert_eq!(back, reply);
}

#[test]
fn an_accounts_spend_is_kept_to_its_thirty_days() {
    use skyelab_protocol::{AccountInfo, DaySpend, MachineResources, SPEND_DAYS};
    let day = |days_ago| DaySpend {
        days_ago,
        cost_micros: 1,
        tokens: 1,
        turns: 1,
    };
    let sent = MachineResources {
        accounts: vec![AccountInfo {
            spend: vec![day(0), day(SPEND_DAYS - 1), day(SPEND_DAYS), day(400)],
            ..AccountInfo::default()
        }],
        ..MachineResources::default()
    };
    let kept = sent.bounded();
    assert_eq!(kept.accounts[0].spend, [day(0), day(SPEND_DAYS - 1)]);
    // An older machine sends none: the field is optional on the wire.
    let old: AccountInfo =
        serde_json::from_value(json!({"id": "a", "label": "A", "provider": "claude"})).unwrap();
    assert!(old.spend.is_empty());
}

#[test]
fn a_sent_spend_cannot_overflow_its_thirty_day_sum() {
    use skyelab_protocol::{AccountInfo, DaySpend, MachineResources};
    let day = |days_ago| DaySpend {
        days_ago,
        cost_micros: u64::MAX,
        tokens: u64::MAX,
        turns: u32::MAX,
    };
    let kept = MachineResources {
        accounts: vec![AccountInfo {
            spend: (0..30).map(day).collect(),
            ..AccountInfo::default()
        }],
        ..MachineResources::default()
    }
    .bounded();
    let spend = &kept.accounts[0].spend;
    let sum = |f: fn(&DaySpend) -> u64| spend.iter().try_fold(0u64, |s, d| s.checked_add(f(d)));
    assert!(sum(|d| d.tokens).is_some() && sum(|d| d.cost_micros).is_some());
    // Twice the tokens (the Usage page adds them as input) still fit.
    assert!(sum(|d| d.tokens).and_then(|t| t.checked_mul(2)).is_some());
}

#[test]
fn a_path_with_invisible_characters_is_not_plain() {
    use skyelab_protocol::plain_path;
    assert!(!plain_path("src/ma\u{202e}in.rs"));
    assert!(!plain_path("a\u{200b}b"));
    // A drive-letter path is absolute on Windows, whatever machine reads it.
    assert!(!plain_path("C:/Windows/win.ini"));
    assert!(!plain_path("c:relative"));
    assert!(plain_path("src/a:b.rs"));
    assert!(plain_path("src/main.rs"));
}
