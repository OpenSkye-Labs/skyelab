//! The Sharing page's scope checkboxes (1.11): a new Allow may only run threads; ticking Browse folders saves and
//! applies it at once, on the open connection; unticking one holds even when it can't be saved.

use super::approval::{client, requests, sharing, wait_for};
use super::*;
use skyelab_client::Update;
use skyelab_core::DeviceScope;

const KEY: &str = "3333333333333333333333333333333333333333333333333333333333333333";

fn saved_scopes(path: &Path) -> Vec<DeviceScope> {
    AppSettings::load(path).expect("settings").approved_devices[0]
        .scopes
        .clone()
}

fn set(s: &super::approval::Sharing, scope: DeviceScope, on: bool, cx: &mut VisualTestContext) {
    let (node_id, key_hash) = s.remote.read_with(cx, |r, _| {
        (
            r.approved[0].node_id.clone(),
            r.approved[0].key_hash.clone(),
        )
    });
    let a = SetDeviceScope {
        node_id,
        key_hash,
        scope,
        on,
    };
    s.remote.update(cx, |r, cx| r.set_scope(&a, cx));
}

fn browse_code(phone: &skyelab_client::Client, dir: &Path) -> Option<ErrorCodeOf> {
    match phone.browse_folder(format!("{}/", dir.display())).recv() {
        Ok(_) => None,
        Err(skyelab_client::Error::Rpc(e)) => Some(e.code),
        Err(e) => panic!("{e:?}"),
    }
}

type ErrorCodeOf = skyelab_protocol::ErrorCode;

#[gpui::test]
fn scopes_are_saved_applied_live_and_turned_off_safely(cx: &mut TestAppContext) {
    let (s, cx) = sharing(cx);
    let phone = client(&s.remote, KEY, cx);
    wait_until(cx, "the request", |cx| requests(&s.remote, cx).len() == 1);
    let r = requests(&s.remote, cx).remove(0);
    s.remote
        .update(cx, |remote, cx| remote.allow(&r.node_id, &r.key_hash, cx));
    wait_for(
        &phone,
        "connected",
        |u| matches!(u, Update::Connected(_)),
        cx,
    );
    assert_eq!(saved_scopes(&s.settings), [DeviceScope::OperateThreads]);
    // Folders are shared only by a machine with an account.
    let accounts = s.settings.with_file_name("accounts.toml");
    let config_dir = account_dir(&s.settings);
    std::fs::write(
        &accounts,
        format!("[[account]]\nid = \"work\"\nlabel = \"Work\"\nconfig_dir = {config_dir:?}\n"),
    )
    .expect("accounts.toml");
    // A project's folder: inside what another device may reach here.
    let folder = tempfile::tempdir().expect("tempdir");
    s.store
        .lock()
        .expect("store")
        .create_project(
            "demo",
            &std::fs::canonicalize(folder.path()).expect("canon"),
        )
        .expect("project");
    // The daemon answers browse itself, off the UI thread: no pumping needed.
    let browse = |_: &mut VisualTestContext| browse_code(&phone, folder.path());
    assert_eq!(browse(cx), Some(ErrorCodeOf::NotPermitted));

    set(&s, DeviceScope::BrowseFolders, true, cx);
    assert_eq!(
        saved_scopes(&s.settings),
        [DeviceScope::OperateThreads, DeviceScope::BrowseFolders]
    );
    assert_eq!(browse(cx), None, "the open connection may browse now");

    // Saving fails (the folder is read-only): the scope goes all the same, and stays gone.
    let dir = s.settings.parent().expect("dir").to_owned();
    let perms = |mode| {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).expect("chmod");
    };
    perms(0o500);
    set(&s, DeviceScope::BrowseFolders, false, cx);
    let error = s.remote.read_with(cx, |r, _| r.approval_error.clone());
    perms(0o700);
    assert!(error.is_some(), "the failed save shows");
    assert_eq!(browse(cx), Some(ErrorCodeOf::NotPermitted));
    // The next save writes the file without it.
    set(&s, DeviceScope::AddProjects, true, cx);
    assert_eq!(
        saved_scopes(&s.settings),
        [DeviceScope::OperateThreads, DeviceScope::AddProjects]
    );
    assert_eq!(browse(cx), Some(ErrorCodeOf::NotPermitted));
}

/// An account dir for the test: hidden, beside the settings, never inside a folder another device browses.
fn account_dir(settings: &Path) -> String {
    settings
        .with_file_name(".claude-work")
        .display()
        .to_string()
}
