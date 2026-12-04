//! Protocol 1.11: browsing folders and adding a project on another machine, and the scope refusal.

use serde_json::json;
use skyelab_protocol::{
    Call, ErrorCode, FolderEntry, FolderListing, MAX_FOLDERS, PROJECTS_SINCE_MINOR, Project, Reply,
    Request, VERSION,
};

#[test]
fn version_carries_the_project_calls() {
    assert_eq!(PROJECTS_SINCE_MINOR, 11);
    const { assert!(VERSION.minor >= PROJECTS_SINCE_MINOR) };
}

#[test]
fn browse_and_add_round_trip() {
    let browse: Request = serde_json::from_value(
        json!({"id": 1, "method": "browse_folder", "params": {"path": "~/code/a"}}),
    )
    .unwrap();
    assert_eq!(
        browse.call,
        Call::BrowseFolder {
            path: "~/code/a".into()
        }
    );
    // Without an account: only for a folder already bound there.
    let add: Request = serde_json::from_value(
        json!({"id": 2, "method": "add_project", "params": {"path": "/w/app"}}),
    )
    .unwrap();
    assert_eq!(
        add.call,
        Call::AddProject {
            path: "/w/app".into(),
            account_id: None
        }
    );
    let reply = Reply::ProjectAdded(Project {
        id: 3,
        name: "app".into(),
        path: "/w/app".into(),
        created_at: 0,
    });
    let back: Reply = serde_json::from_str(&serde_json::to_string(&reply).unwrap()).unwrap();
    assert_eq!(back, reply);
    let code: ErrorCode = serde_json::from_value(json!("not_permitted")).unwrap();
    assert_eq!(code, ErrorCode::NotPermitted);
}

#[test]
fn a_listing_is_bounded_on_the_client() {
    let entry = FolderEntry {
        name: "a\u{202E}b".into(),
        path: "/w/".to_owned() + &"x".repeat(10_000),
        complete: "~/a/".into(),
        git: true,
        branch: Some("main\u{0007}".into()),
    };
    let listing = FolderListing {
        dir: "/w".into(),
        typed: None,
        folders: vec![entry; MAX_FOLDERS + 50],
    }
    .bounded();
    assert_eq!(listing.folders.len(), MAX_FOLDERS);
    let f = &listing.folders[0];
    assert_eq!(f.name, "ab");
    assert_eq!(f.branch.as_deref(), Some("main"));
    assert_eq!(f.path.chars().count(), skyelab_protocol::MAX_BROWSE_PATH);
}
