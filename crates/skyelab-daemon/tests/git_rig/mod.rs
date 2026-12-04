//! The `git` tests' machine: a real repo in a fake home with hidden files, links out and threads in, below and
//! outside it, served by a daemon whose fake app records every op it gets.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::common::*;
use skyelab_core::DeviceScope;
use skyelab_daemon::testing::{FakeTailnet, Peer, approvals};
use skyelab_daemon::{Agents, Backend, StoreBackend};
use skyelab_protocol::{Call, GitAt, GitOp, GitReply, Reply, RpcError, ServerMessage};
use skyelab_store::Store;

/// What the fake app says changed: in `src`, at the root, hidden, two links out (`key` into `~/.ssh`, `out` to a folder
/// outside every root) and a path that climbs.
pub const CHANGED: [&str; 6] = [
    "src/main.rs",
    "README.md",
    "src/.env",
    "key",
    "out",
    "src/../README.md",
];

pub type Seen = Arc<Mutex<Vec<(Option<i64>, PathBuf, GitOp)>>>;

pub struct Agent(Seen);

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
    fn git(&self, thread_id: Option<i64>, dir: &Path, op: GitOp) -> Result<GitReply, RpcError> {
        self.0
            .lock()
            .expect("seen lock")
            .push((thread_id, dir.to_owned(), op));
        Ok(
            match self.0.lock().expect("seen lock").last().map(|s| &s.2) {
                Some(GitOp::Changes { .. }) => GitReply::Changes(skyelab_protocol::WireChanges {
                    files: CHANGED
                        .map(|p| skyelab_protocol::ChangedFile {
                            path: p.into(),
                            old_path: None,
                            status: skyelab_protocol::FileStatus::Added,
                            binary: false,
                        })
                        .into(),
                    rows: (0..CHANGED.len())
                        .map(|file| skyelab_protocol::DiffRow::File { file })
                        .collect(),
                    pending: CHANGED.map(Into::into).into(),
                    ..Default::default()
                }),
                // A whole-repo count, as git status gives it: the daemon counts again by the folder rule.
                Some(GitOp::Branch) => GitReply::Branch(skyelab_protocol::BranchInfo {
                    changed: Some(99),
                    repo: true,
                    ..Default::default()
                }),
                _ => GitReply::Done { note: "ran".into() },
            },
        )
    }
}

pub struct Rig {
    pub daemon: skyelab_daemon::Daemon,
    pub seen: Seen,
    pub home: tempfile::TempDir,
    /// The thread in `~/code/app`, one in its `src` (the repo's root is above it), and one whose folder is outside
    /// every root.
    pub thread: i64,
    pub sub: i64,
    pub outside: i64,
    pub project: i64,
    pub store: Arc<Mutex<Store>>,
    pub _elsewhere: tempfile::TempDir,
}

pub fn rig(scopes: &[DeviceScope]) -> Rig {
    let home = tempfile::tempdir().expect("tempdir");
    let elsewhere = tempfile::tempdir().expect("tempdir");
    let app = home.path().join("code/app");
    std::fs::create_dir_all(app.join("src")).expect("app");
    // A real repo: the daemon asks git where its root is.
    let init = std::process::Command::new("git")
        .env_clear()
        .envs(skyelab_core::env::inherited_agent_env(false))
        .args(["init", "-q"])
        .arg(&app)
        .status()
        .expect("git");
    assert!(init.success(), "git init");
    std::fs::write(app.join(".env"), "SECRET=1\n").expect("env");
    std::fs::write(app.join("README.md"), "hello\n").expect("readme");
    std::fs::write(app.join("src/blob.bin"), [0u8, 1, 2]).expect("bin");
    std::fs::write(home.path().join("private.txt"), "home file\n").expect("home");
    std::fs::create_dir_all(home.path().join(".ssh")).expect("ssh");
    std::fs::write(home.path().join(".ssh/id"), "key\n").expect("key");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(home.path().join(".ssh/id"), app.join("key")).expect("link");
        std::os::unix::fs::symlink(elsewhere.path(), app.join("out")).expect("link");
    }
    let store = Store::open_in_memory().expect("store");
    let p = store.create_project("app", &app).expect("project");
    let new = |cwd: &Path| {
        let row = skyelab_store::NewThread {
            project_id: p.id,
            title: "t",
            cwd,
            account_id: "work",
            status: "idle",
        };
        store.create_thread(&row).expect("thread").id
    };
    let thread = new(&app);
    let sub = new(&app.join("src"));
    let outside = new(elsewhere.path());
    let store = Arc::new(Mutex::new(store));
    // A machine with no account shares no folders (1.11): one, as `sharing_backend` writes it.
    let accounts = home.path().join(".accounts.toml");
    let config_dir = home.path().join(".claude-work").display().to_string();
    let text =
        format!("[[account]]\nid = \"work\"\nlabel = \"Work\"\nconfig_dir = {config_dir:?}\n");
    std::fs::write(&accounts, text).expect("accounts.toml");
    let seen = Seen::default();
    let backend: Arc<dyn Backend> = Arc::new(
        StoreBackend::shared(store.clone(), Agent(seen.clone()), Some(accounts))
            .with_home(Some(home.path().to_owned())),
    );
    let mut config = test_config();
    config.scopes = vec![(approvals()[0].clone(), scopes.to_vec())];
    let daemon = start(FakeTailnet::new(Peer::Own), backend, config);
    Rig {
        daemon,
        seen,
        home,
        thread,
        sub,
        outside,
        project: p.id,
        store,
        _elsewhere: elsewhere,
    }
}

pub fn ask(rig: &Rig, at: GitAt, op: GitOp) -> Result<GitReply, RpcError> {
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    send(&mut ws, 2, Call::Git { at, op });
    match recv(&mut ws) {
        Some(ServerMessage::Response {
            result: Reply::Git(r),
            ..
        }) => Ok(*r),
        Some(ServerMessage::Error { error, .. }) => Err(error),
        other => panic!("unexpected {other:?}"),
    }
}

pub const BOTH: [DeviceScope; 2] = [DeviceScope::BrowseFolders, DeviceScope::OperateThreads];
