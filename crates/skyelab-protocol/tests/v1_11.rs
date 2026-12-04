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
    let reply = Reply::ProjectAdded(Box::new(Project {
        account_id: None,
        id: 3,
        name: "app".into(),
        path: "/w/app".into(),
        created_at: 0,
        provider: Some("claude".into()),
        scripts: Vec::new(),
    }));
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
    // Each path would come back changed (cut), so none is kept: it could name another folder there.
    assert!(listing.folders.is_empty());
    let kept = FolderListing {
        dir: "/w".into(),
        typed: Some("/w/a\u{200B}b".into()),
        folders: vec![
            FolderEntry {
                name: "a\u{202E}b".into(),
                path: "/w/ab".into(),
                complete: "~/ab/".into(),
                git: true,
                branch: Some("main\u{0007}".into()),
            };
            MAX_FOLDERS + 50
        ],
    }
    .bounded();
    assert_eq!(
        kept.typed, None,
        "a zero-width path is dropped, not cleaned into a sibling"
    );
    assert_eq!(kept.folders.len(), MAX_FOLDERS);
    assert_eq!(kept.folders[0].name, "ab");
    assert_eq!(kept.folders[0].branch.as_deref(), Some("main"));
}

#[test]
fn the_path_limit_is_in_bytes() {
    let long = "/é".repeat(1500); // 4500 bytes, 3000 characters
    let listing = FolderListing {
        dir: long.clone(),
        typed: Some(long.clone()),
        folders: vec![FolderEntry {
            name: "a".into(),
            path: long.clone(),
            complete: "~/a/".into(),
            git: false,
            branch: None,
        }],
    }
    .bounded();
    assert_eq!(listing.typed, None, "TYPED KEPT");
    assert!(listing.folders.is_empty(), "PATH KEPT");
    assert!(
        listing.dir.len() <= skyelab_protocol::MAX_BROWSE_PATH,
        "DIR {} bytes",
        listing.dir.len()
    );
}
