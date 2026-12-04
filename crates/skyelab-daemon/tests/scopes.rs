//! Per-device scopes (1.11): every call after hello is checked here against the device's scopes, and the folder
//! calls answer only within them.

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use common::*;
use skyelab_core::DeviceScope;
use skyelab_daemon::testing::{FakeTailnet, Peer, approvals};
use skyelab_daemon::{Agents, Backend, StoreBackend};
use skyelab_protocol::{Call, ErrorCode, Project, Reply, RpcError, ServerMessage};
use skyelab_store::Store;

/// Records `add_project` and lists it, as the app would after binding.
#[derive(Default)]
struct Adds(Mutex<Vec<(PathBuf, Option<String>)>>);

struct Agent(Arc<Adds>);

impl Agents for Agent {
    fn start_thread(&self, _: i64, _: &str) -> Result<i64, RpcError> {
        Ok(1)
    }
    fn send_message(&self, _: i64, _: &str) -> Result<(), RpcError> {
        Ok(())
    }
    fn interrupt(&self, _: i64) -> Result<(), RpcError> {
        Ok(())
    }
    fn add_project(&self, dir: &Path, account: Option<&str>) -> Result<Project, RpcError> {
        self.0
            .0
            .lock()
            .expect("adds lock")
            .push((dir.to_owned(), account.map(str::to_owned)));
        Ok(Project {
            id: 9,
            name: "app".into(),
            path: dir.display().to_string(),
            created_at: 0,
            provider: None,
            scripts: Vec::new(),
        })
    }
}

struct Rig {
    daemon: skyelab_daemon::Daemon,
    adds: Arc<Adds>,
    home: tempfile::TempDir,
}

fn rig(scopes: Option<Vec<DeviceScope>>) -> Rig {
    let home = tempfile::tempdir().expect("tempdir");
    let adds = Arc::new(Adds::default());
    let backend: Arc<dyn Backend> = Arc::new(
        StoreBackend::new(Store::open_in_memory().expect("store"), Agent(adds.clone()))
            .with_home(Some(home.path().to_owned())),
    );
    let mut config = test_config();
    if let Some(scopes) = scopes {
        config.scopes = vec![(approvals()[0].clone(), scopes)];
    }
    let daemon = start(FakeTailnet::new(Peer::Own), backend, config);
    Rig { daemon, adds, home }
}

fn ask(rig: &Rig, call: Call) -> Option<ServerMessage> {
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    send(&mut ws, 2, call);
    recv(&mut ws)
}

fn refused(msg: Option<ServerMessage>) -> String {
    match msg {
        Some(ServerMessage::Error { error, .. }) if error.code == ErrorCode::NotPermitted => {
            error.message
        }
        other => panic!("expected not_permitted, got {other:?}"),
    }
}

#[test]
fn an_approval_without_scopes_runs_threads_but_cannot_browse_or_add() {
    let rig = rig(None);
    assert!(matches!(
        ask(&rig, Call::ListProjects),
        Some(ServerMessage::Response {
            result: Reply::Projects(_),
            ..
        })
    ));
    let why = refused(ask(&rig, Call::BrowseFolder { path: "~/".into() }));
    assert!(why.contains("Browse folders"), "{why}");
    let why = refused(ask(
        &rig,
        Call::AddProject {
            path: "~/".into(),
            account_id: Some("work".into()),
        },
    ));
    assert!(why.contains("Add projects"), "{why}");
    assert!(rig.adds.0.lock().unwrap().is_empty(), "nothing was added");
}

#[test]
fn with_operate_off_only_hello_answers() {
    let rig = rig(Some(vec![DeviceScope::BrowseFolders]));
    refused(ask(&rig, Call::ListProjects));
    refused(ask(&rig, Call::SubscribeShell));
    refused(ask(
        &rig,
        Call::StartThread {
            project_id: 1,
            prompt: "hi".into(),
            options: None,
        },
    ));
}

#[test]
fn browse_lists_folders_only_and_never_hidden_ones() {
    let rig = rig(Some(vec![DeviceScope::BrowseFolders]));
    let code = rig.home.path().join("code");
    std::fs::create_dir_all(code.join("app/.git")).unwrap();
    std::fs::write(code.join("app/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::create_dir_all(code.join(".secret")).unwrap();
    std::fs::write(code.join("notes.txt"), "x").unwrap();
    let listing = |path: &str| match ask(&rig, Call::BrowseFolder { path: path.into() }) {
        Some(ServerMessage::Response {
            result: Reply::Folders(l),
            ..
        }) => l,
        other => panic!("{other:?}"),
    };
    let l = listing("~/code/");
    let names: Vec<_> = l.folders.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["app"]);
    assert!(l.folders[0].git);
    assert_eq!(l.folders[0].branch.as_deref(), Some("main"));
    assert_eq!(
        l.folders[0].complete,
        format!("~/code/app{}", std::path::MAIN_SEPARATOR)
    );
    let real = std::fs::canonicalize(&code).unwrap();
    assert_eq!(
        l.dir,
        real.display().to_string(),
        "the listed folder, links followed"
    );
    assert_eq!(
        l.typed.as_deref(),
        Some(real.display().to_string().as_str())
    );
    // Another device never sees a hidden folder, even typed (unlike the local page).
    let l = listing("~/code/.");
    assert!(l.folders.is_empty(), "{:?}", l.folders);
    // Not a path, a missing folder, an oversized one.
    assert_eq!(
        error_code(ask(
            &rig,
            Call::BrowseFolder {
                path: "code".into()
            }
        )),
        ErrorCode::BadRequest
    );
    assert_eq!(
        error_code(ask(
            &rig,
            Call::BrowseFolder {
                path: "~/nope/".into()
            }
        )),
        ErrorCode::NotFound
    );
    let long = format!("/{}", "a".repeat(5000));
    assert_eq!(
        error_code(ask(&rig, Call::BrowseFolder { path: long })),
        ErrorCode::BadRequest
    );
}

#[test]
fn add_project_passes_the_real_folder_to_the_app() {
    let rig = rig(Some(vec![DeviceScope::AddProjects]));
    let app = rig.home.path().join("code/app");
    std::fs::create_dir_all(&app).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&app, rig.home.path().join("link")).unwrap();
    let call = |path: &str| Call::AddProject {
        path: path.into(),
        account_id: Some("work".into()),
    };
    assert!(matches!(
        ask(&rig, call("~/code/app")),
        Some(ServerMessage::Response {
            result: Reply::ProjectAdded(_),
            ..
        })
    ));
    #[cfg(unix)]
    ask(&rig, call("~/link"));
    assert_eq!(
        error_code(ask(&rig, call("~/missing"))),
        ErrorCode::NotFound
    );
    assert_eq!(
        error_code(ask(&rig, call("relative"))),
        ErrorCode::BadRequest
    );
    let real = std::fs::canonicalize(&app).unwrap();
    let adds = rig.adds.0.lock().unwrap();
    assert!(
        adds.iter()
            .all(|(dir, account)| *dir == real && account.as_deref() == Some("work")),
        "{adds:?}"
    );
}

#[test]
fn a_scope_change_applies_to_the_next_call_without_closing_the_connection() {
    let rig = rig(None);
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    send(&mut ws, 2, Call::BrowseFolder { path: "~/".into() });
    refused(recv(&mut ws));
    let set = |scopes| {
        rig.daemon
            .set_scopes(vec![(approvals()[0].clone(), scopes)])
    };
    set(vec![
        DeviceScope::OperateThreads,
        DeviceScope::BrowseFolders,
    ]);
    send(&mut ws, 3, Call::BrowseFolder { path: "~/".into() });
    assert!(matches!(
        recv(&mut ws),
        Some(ServerMessage::Response {
            result: Reply::Folders(_),
            ..
        })
    ));
    set(vec![DeviceScope::OperateThreads]);
    send(&mut ws, 4, Call::BrowseFolder { path: "~/".into() });
    refused(recv(&mut ws));
}

/// Run threads going off or back on closes the device's connections: the client reconnects and subscribes again,
/// so its shell and resources streams stop with the scope and come back with it.
#[test]
fn run_threads_changing_closes_the_connection_so_streams_restart() {
    let rig = rig(None);
    let set = |scopes| {
        rig.daemon
            .set_scopes(vec![(approvals()[0].clone(), scopes)])
    };
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    send(&mut ws, 2, Call::SubscribeShell);
    assert!(matches!(
        recv(&mut ws),
        Some(ServerMessage::Response { .. })
    ));
    set(vec![DeviceScope::BrowseFolders]);
    assert!(
        recv(&mut ws).is_none(),
        "NOT CLOSED when Run threads went off"
    );
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    send(&mut ws, 3, Call::SubscribeShell);
    refused(recv(&mut ws));
    set(vec![DeviceScope::OperateThreads]);
    assert!(
        recv(&mut ws).is_none(),
        "NOT CLOSED when Run threads came back"
    );
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    send(&mut ws, 4, Call::SubscribeShell);
    assert!(
        matches!(
            recv(&mut ws),
            Some(ServerMessage::Response {
                result: Reply::Shell(_),
                ..
            })
        ),
        "the stream starts again"
    );
}

#[test]
#[cfg(unix)]
fn nothing_outside_home_projects_or_bindings_is_listed_or_added() {
    let rig = rig(Some(vec![
        DeviceScope::BrowseFolders,
        DeviceScope::AddProjects,
    ]));
    let outside = tempfile::tempdir().expect("outside");
    let outside_real = std::fs::canonicalize(outside.path()).expect("canon");
    std::fs::create_dir_all(outside.path().join("secret")).expect("mkdir");
    let home = rig.home.path();
    std::fs::create_dir_all(home.join("projects/web")).expect("mkdir");
    std::fs::create_dir_all(home.join(".ssh/keys")).expect("mkdir");
    std::os::unix::fs::symlink(&outside_real, home.join("projects/escape")).expect("link");
    let listing = match ask(
        &rig,
        Call::BrowseFolder {
            path: "~/projects/".into(),
        },
    ) {
        Some(ServerMessage::Response {
            result: Reply::Folders(l),
            ..
        }) => l,
        other => panic!("{other:?}"),
    };
    let names: Vec<_> = listing.folders.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["web"], "a link pointing out isn't listed");
    let outside_path = format!("{}/", outside_real.display());
    for call in [
        Call::BrowseFolder {
            path: outside_path.clone(),
        },
        Call::BrowseFolder {
            path: "~/projects/escape/".into(),
        },
        Call::AddProject {
            path: "~/projects/escape/secret".into(),
            account_id: Some("w".into()),
        },
        Call::AddProject {
            path: outside_path,
            account_id: Some("w".into()),
        },
        Call::AddProject {
            path: "~/.ssh/keys".into(),
            account_id: Some("w".into()),
        },
    ] {
        assert_eq!(
            error_code(ask(&rig, call.clone())),
            ErrorCode::NotPermitted,
            "{call:?}"
        );
    }
    let dots = Call::AddProject {
        path: "~/projects/../.ssh".into(),
        account_id: Some("w".into()),
    };
    assert_eq!(error_code(ask(&rig, dots)), ErrorCode::BadRequest);
    assert!(
        rig.adds.0.lock().expect("adds").is_empty(),
        "nothing reached the app"
    );
}
