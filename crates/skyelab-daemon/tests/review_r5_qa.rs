//! QA on R5: SkyeLab's own data, account config dirs and the platform app-data trees are never browsed or added;
//! hidden folders are never listed, even behind a link; hidden or denied paths answer alike whether they exist; and
//! no refusal names a path.

mod common;

use std::path::Path;
use std::sync::{Arc, Mutex};

use common::*;
use skyelab_core::{Account, AccountsConfig, DeviceScope, Provider};
use skyelab_daemon::testing::{FakeTailnet, Peer, approvals};
use skyelab_daemon::{Backend, NotWired, StoreBackend};
use skyelab_protocol::{Call, ErrorCode, FolderListing, Reply, ServerMessage};
use skyelab_store::Store;

struct Rig {
    daemon: skyelab_daemon::Daemon,
    home: std::path::PathBuf,
    accounts: std::path::PathBuf,
    _dir: tempfile::TempDir,
}

/// Home with `projects/web`, a SkyeLab data dir under `Library`, `.ssh`, an account dir `accounts/work`, and
/// `projects/innocent -> ~/.ssh`. The daemon sees home through a link (as `/tmp` is on macOS), and a second account's
/// dir `pending-accounts/new` isn't created yet (before its first login). No `AppData`: it is denied while missing.
fn rig() -> Rig {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path())
        .expect("canon")
        .join("home");
    for d in [
        "projects/web",
        "Library/Application Support/skyelab-dev/tls",
        ".ssh/keys",
        "accounts/work/sub",
        "pending-accounts",
    ] {
        std::fs::create_dir_all(home.join(d)).expect("mkdir");
    }
    #[cfg(unix)]
    let linked = {
        let linked = dir.path().join("linked-home");
        std::os::unix::fs::symlink(home.join(".ssh"), home.join("projects/innocent"))
            .expect("link");
        std::os::unix::fs::symlink(&home, &linked).expect("home link");
        linked
    };
    #[cfg(not(unix))]
    let linked = home.clone();
    let account = |id: &str, config_dir: std::path::PathBuf| Account {
        id: id.into(),
        label: id.into(),
        provider: Provider::Claude,
        config_dir,
        gh_config_dir: None,
        ssh_agent: false,
    };
    let config = AccountsConfig {
        accounts: vec![
            account("work", home.join("accounts/work")),
            account("new", linked.join("pending-accounts/new")),
        ],
        ..AccountsConfig::default()
    };
    let accounts = dir.path().join("accounts.toml");
    config.save(&accounts).expect("save");
    let backend: Arc<dyn Backend> = Arc::new(
        StoreBackend::shared(
            Arc::new(Mutex::new(Store::open_in_memory().expect("store"))),
            NotWired,
            Some(accounts.clone()),
        )
        .with_home(Some(linked)),
    );
    let mut config = test_config();
    config.scopes = vec![(
        approvals()[0].clone(),
        vec![DeviceScope::BrowseFolders, DeviceScope::AddProjects],
    )];
    let daemon = start(FakeTailnet::new(Peer::Own), backend, config);
    Rig {
        daemon,
        home,
        accounts,
        _dir: dir,
    }
}

fn ask(rig: &Rig, call: Call) -> Option<ServerMessage> {
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    send(&mut ws, 2, call);
    recv(&mut ws)
}

fn browse(path: &str) -> Call {
    Call::BrowseFolder { path: path.into() }
}

fn add(path: &str) -> Call {
    Call::AddProject {
        path: path.into(),
        account_id: Some("work".into()),
    }
}

/// The refusal's code; its text must name no path.
fn refused(rig: &Rig, call: Call) -> ErrorCode {
    match ask(rig, call.clone()) {
        Some(ServerMessage::Error { error, .. }) => {
            let home = rig.home.display().to_string();
            assert!(
                !error.message.contains('/') && !error.message.contains(&home),
                "PATH IN REFUSAL for {call:?}: {}",
                error.message
            );
            error.code
        }
        other => panic!("REACHED for {call:?}: {other:?}"),
    }
}

fn listing(rig: &Rig, path: &str) -> FolderListing {
    match ask(rig, browse(path)) {
        Some(ServerMessage::Response {
            result: Reply::Folders(l),
            ..
        }) => l,
        other => panic!("{other:?}"),
    }
}

#[test]
fn skyelab_data_account_dirs_and_app_data_are_never_reached() {
    let rig = rig();
    for path in [
        "~/Library/",
        "~/Library/Application Support/skyelab-dev/",
        "~/Library/Application Support/skyelab-dev/tls/",
        "~/accounts/work/",
        "~/accounts/work/sub/",
        "~/AppData/",
    ] {
        assert_eq!(
            refused(&rig, browse(path)),
            ErrorCode::NotPermitted,
            "browse {path}"
        );
    }
    for path in [
        "~/Library",
        "~/Library/Application Support/skyelab-dev",
        "~/accounts/work",
        "~/accounts/work/sub",
        "~/accounts", // holds an account dir
        "~/AppData",
    ] {
        assert_eq!(
            refused(&rig, add(path)),
            ErrorCode::NotPermitted,
            "add {path}"
        );
    }
    let names: Vec<String> = listing(&rig, "~/")
        .folders
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert!(
        !names.iter().any(|n| n == "Library" || n == "AppData"),
        "DENIED LISTED: {names:?}"
    );
}

#[test]
fn hidden_folders_are_never_listed_even_behind_a_link() {
    let rig = rig();
    let dots = listing(&rig, "~/.");
    assert!(dots.folders.is_empty(), "HIDDEN LISTED: {:?}", dots.folders);
    let names: Vec<String> = listing(&rig, "~/projects/")
        .folders
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert_eq!(names, ["web"], "a link to ~/.ssh isn't listed");
    #[cfg(unix)] // the link exists only there
    assert_eq!(
        refused(&rig, add("~/projects/innocent")),
        ErrorCode::NotPermitted
    );
}

#[test]
fn hidden_or_denied_paths_answer_alike_whether_they_exist() {
    let rig = rig();
    for (exists, missing) in [
        ("~/.ssh/", "~/.nonexistent/"),
        ("~/.ssh/keys/", "~/.ssh/nope/"),
        ("~/Library/Application Support/", "~/Library/Nope/"),
    ] {
        assert_eq!(
            refused(&rig, browse(exists)),
            refused(&rig, browse(missing)),
            "ORACLE {exists} vs {missing}"
        );
        assert_eq!(
            refused(&rig, add(exists.trim_end_matches('/'))),
            refused(&rig, add(missing.trim_end_matches('/'))),
            "ORACLE add {exists} vs {missing}"
        );
    }
    // A plain missing folder inside a root still says so.
    assert_eq!(refused(&rig, browse("~/nope/")), ErrorCode::NotFound);
}

#[test]
fn home_and_denied_folders_are_not_offered_to_add() {
    let rig = rig();
    assert_eq!(listing(&rig, "~/").typed, None, "home isn't offered");
    assert_eq!(listing(&rig, "~").typed, None);
    assert!(
        listing(&rig, "~/projects/web").typed.is_some(),
        "a plain folder is"
    );
    let _ = Path::new("");
}

#[test]
fn a_denied_folder_not_created_yet_counts_through_a_linked_parent() {
    let rig = rig();
    assert_eq!(
        refused(&rig, add("~/pending-accounts")),
        ErrorCode::NotPermitted,
        "PARENT ADDED"
    );
    assert_eq!(
        listing(&rig, "~/pending-accounts").typed,
        None,
        "PARENT OFFERED"
    );
    assert_eq!(
        refused(&rig, browse("~/pending-accounts/new/")),
        ErrorCode::NotPermitted
    );
    assert_eq!(
        refused(&rig, browse("~/AppData/")),
        ErrorCode::NotPermitted,
        "MISSING APPDATA"
    );
    #[cfg(any(target_os = "macos", windows))]
    assert_eq!(
        refused(&rig, browse("~/appdata/")),
        ErrorCode::NotPermitted,
        "CASE"
    );
}

#[test]
fn unreadable_accounts_toml_shares_no_folders() {
    let rig = rig();
    std::fs::write(&rig.accounts, "not [valid toml").expect("break it");
    // Its account dirs can't be told apart now: nothing is browsed or added rather than all of them.
    for call in [browse("~/projects/"), add("~/projects/web")] {
        match ask(&rig, call.clone()) {
            Some(ServerMessage::Error { error, .. }) => policy_refusal(&error),
            other => panic!("FAIL OPEN for {call:?}: {other:?}"),
        }
    }
}

#[test]
#[cfg(unix)]
fn a_dangling_link_into_a_hidden_folder_is_refused_like_a_live_one() {
    let rig = rig();
    std::os::unix::fs::symlink(
        rig.home.join(".ssh/new"),
        rig.home.join("projects/dangling"),
    )
    .expect("link");
    assert_eq!(
        refused(&rig, browse("~/projects/dangling/")),
        ErrorCode::NotPermitted,
        "DANGLING"
    );
    assert_eq!(
        refused(&rig, add("~/projects/dangling")),
        ErrorCode::NotPermitted
    );
}

#[test]
fn a_worktree_never_shows_the_branch_of_a_hidden_gitdir() {
    let rig = rig();
    let gitdir = rig.home.join(".private-repo/.git/worktrees/x");
    std::fs::create_dir_all(&gitdir).expect("mkdir");
    std::fs::write(gitdir.join("HEAD"), "ref: refs/heads/secret-branch\n").expect("head");
    std::fs::create_dir_all(rig.home.join("projects/wt")).expect("mkdir");
    std::fs::write(
        rig.home.join("projects/wt/.git"),
        format!("gitdir: {}\n", gitdir.display()),
    )
    .expect("git file");
    let wt = listing(&rig, "~/projects/")
        .folders
        .into_iter()
        .find(|f| f.name == "wt")
        .expect("listed");
    assert_eq!(wt.branch, None, "BRANCH LEAKED");
    assert!(!wt.git);
}

#[test]
fn a_worktree_gitdir_hidden_below_a_repos_git_shows_no_branch() {
    let rig = rig();
    let private = rig.home.join("projects/repo/.git/.private");
    std::fs::create_dir_all(&private).expect("mkdir");
    std::fs::write(private.join("HEAD"), "ref: refs/heads/secret-branch\n").expect("head");
    std::fs::create_dir_all(rig.home.join("projects/wt2")).expect("mkdir");
    std::fs::write(
        rig.home.join("projects/wt2/.git"),
        format!("gitdir: {}\n", private.display()),
    )
    .expect("git file");
    let wt = listing(&rig, "~/projects/")
        .folders
        .into_iter()
        .find(|f| f.name == "wt2")
        .expect("listed");
    assert_eq!(wt.branch, None, "BRANCH LEAKED");
    assert!(!wt.git);
}

#[test]
#[cfg(unix)]
fn a_symlinked_head_into_a_hidden_repo_shows_no_branch() {
    let rig = rig();
    let hidden = rig.home.join(".private-repo/.git");
    std::fs::create_dir_all(&hidden).expect("mkdir");
    std::fs::write(hidden.join("HEAD"), "ref: refs/heads/secret-branch\n").expect("head");
    let git = rig.home.join("projects/repo3/.git");
    std::fs::create_dir_all(&git).expect("mkdir");
    std::os::unix::fs::symlink(hidden.join("HEAD"), git.join("HEAD")).expect("link");
    let repo = listing(&rig, "~/projects/")
        .folders
        .into_iter()
        .find(|f| f.name == "repo3")
        .expect("listed");
    assert_eq!(repo.branch, None, "BRANCH LEAKED through a symlinked HEAD");
}

#[test]
#[cfg(unix)]
fn a_fifo_head_shows_no_branch_and_never_blocks() {
    let rig = rig();
    let git = rig.home.join("projects/repo4/.git");
    std::fs::create_dir_all(&git).expect("mkdir");
    let made = std::process::Command::new("mkfifo")
        .arg(git.join("HEAD"))
        .status()
        .expect("mkfifo");
    assert!(made.success());
    // A blocking open would hang the listing until the test's read times out.
    let repo = listing(&rig, "~/projects/")
        .folders
        .into_iter()
        .find(|f| f.name == "repo4")
        .expect("listed");
    assert_eq!(repo.branch, None);
}

#[test]
fn no_accounts_toml_or_no_accounts_shares_no_folders() {
    let rig = rig();
    for state in ["missing", "empty"] {
        match state {
            "missing" => std::fs::remove_file(&rig.accounts).expect("remove"),
            _ => std::fs::write(&rig.accounts, "").expect("empty"),
        }
        for call in [browse("~/projects/"), add("~/projects/web")] {
            match ask(&rig, call.clone()) {
                Some(ServerMessage::Error { error, .. }) => policy_refusal(&error),
                other => panic!("FAIL OPEN ({state}) for {call:?}: {other:?}"),
            }
        }
    }
}

/// The account-policy refusal itself (no folder shared without readable accounts), not any later error such as
/// `NotWired` from the rig's agents, and naming no path.
fn policy_refusal(error: &skyelab_protocol::RpcError) {
    assert_eq!(error.code, ErrorCode::Internal, "{}", error.message);
    assert!(
        error.message.contains("shares no folders"),
        "{}",
        error.message
    );
    assert!(!error.message.contains('/'), "{}", error.message);
}

#[test]
#[cfg(unix)]
fn a_hidden_name_is_never_listed_even_when_it_points_somewhere_visible() {
    let rig = rig();
    std::os::unix::fs::symlink(rig.home.join("projects/web"), rig.home.join(".short"))
        .expect("link");
    let names: Vec<String> = listing(&rig, "~/.")
        .folders
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert!(names.is_empty(), "HIDDEN NAME LISTED: {names:?}");
}

#[test]
#[cfg(unix)]
fn the_folder_limit_counts_only_what_is_listed() {
    let rig = rig();
    let outside = tempfile::tempdir().expect("outside");
    let dir = rig.home.join("many");
    std::fs::create_dir_all(dir.join("zz-reachable")).expect("mkdir");
    for i in 0..210 {
        std::os::unix::fs::symlink(outside.path(), dir.join(format!("a{i:03}"))).expect("link");
    }
    let names: Vec<String> = listing(&rig, "~/many/")
        .folders
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert_eq!(names, ["zz-reachable"], "LIMIT BEFORE FILTER");
}

#[test]
#[cfg(unix)] // Windows names can't end in a space
fn a_trailing_space_is_part_of_the_folder() {
    let rig = rig();
    std::fs::create_dir_all(rig.home.join("projects/app ")).expect("mkdir");
    let typed = listing(&rig, "~/projects/app ")
        .typed
        .expect("TRAILING SPACE LOST: no Add target");
    assert!(
        typed.ends_with(&format!("app {}", std::path::MAIN_SEPARATOR)),
        "{typed}"
    );
    // What the client keeps of it is exactly what it sends back.
    let kept = FolderListing {
        typed: Some(typed.clone()),
        ..FolderListing::default()
    }
    .bounded();
    assert_eq!(kept.typed.as_deref(), Some(typed.as_str()));
}

#[test]
#[cfg(unix)]
fn a_path_that_is_not_utf8_is_never_an_add_target() {
    use std::os::unix::ffi::OsStrExt as _;
    let rig = rig();
    let odd = rig
        .home
        .join("projects")
        .join(std::ffi::OsStr::from_bytes(b"bad\xff"));
    if std::fs::create_dir(&odd).is_err() {
        return; // this file system takes only UTF-8 names (APFS): nothing to offer lossily
    }
    std::os::unix::fs::symlink(&odd, rig.home.join("projects/lossy")).expect("link");
    let l = listing(&rig, "~/projects/lossy");
    assert_eq!(l.typed, None, "LOSSY ADD TARGET");
    let names: Vec<String> = listing(&rig, "~/projects/")
        .folders
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert!(
        !names.iter().any(|n| n == "lossy"),
        "LOSSY ENTRY: {names:?}"
    );
}
