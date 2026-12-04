use super::{AppSettings, DeviceScope};

#[test]
fn an_approval_from_before_scopes_may_only_run_threads() {
    let s: AppSettings = toml::from_str(
        r#"
[[approved_devices]]
node_id = "nPhone"
key_hash = "ab"
name = "phone"
user = "me"
"#,
    )
    .unwrap();
    assert_eq!(
        s.approved_devices[0].scopes,
        vec![DeviceScope::OperateThreads]
    );
}

#[test]
fn scopes_round_trip_and_an_unknown_one_grants_nothing() {
    let s: AppSettings = toml::from_str(
        r#"
[[approved_devices]]
node_id = "n"
key_hash = "ab"
scopes = ["browse_folders", "add_projects", "fly"]
"#,
    )
    .unwrap();
    let scopes = &s.approved_devices[0].scopes;
    assert_eq!(
        scopes,
        &vec![
            DeviceScope::BrowseFolders,
            DeviceScope::AddProjects,
            DeviceScope::Unknown
        ]
    );
    let back: AppSettings = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
    assert_eq!(back.approved_devices, s.approved_devices);
    // Turned all off stays off: an empty list isn't the older file's missing one.
    let none: AppSettings =
        toml::from_str("[[approved_devices]]\nnode_id = \"n\"\nkey_hash = \"ab\"\nscopes = []\n")
            .unwrap();
    assert!(none.approved_devices[0].scopes.is_empty());
}
