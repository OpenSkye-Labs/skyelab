//! No '@' leaves this machine on a thread row: an email-shaped account id goes out as its published (keyed) id, a label
//! holding an address is left out, and with no secret to key the id it goes out as `private`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use skyelab_core::published_id::published_id;
use skyelab_core::{Account, AccountsConfig};
use skyelab_daemon::{Backend, NotWired, StoreBackend};
use skyelab_store::{NewThread, Store};

const EMAIL: &str = "someone@example.com";
const SECRET: &str = "test-secret-test-secret-test-sec";

fn served(secret: Option<&str>) -> (StoreBackend<NotWired>, i64, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("accounts.toml");
    AccountsConfig {
        accounts: vec![Account {
            id: EMAIL.into(),
            label: EMAIL.into(),
            config_dir: dir.path().join("claude-mail"),
            provider: Default::default(),
            gh_config_dir: None,
            ssh_agent: false,
        }],
        ..AccountsConfig::default()
    }
    .save(&path)
    .expect("save accounts");
    let store = Store::open_in_memory().expect("store");
    let project = store
        .create_project("app", Path::new("/src/app"))
        .expect("project");
    store
        .create_thread(&NewThread {
            project_id: project.id,
            title: "t",
            cwd: Path::new("/src/app"),
            account_id: EMAIL,
            status: "idle",
        })
        .expect("thread");
    let backend = StoreBackend::shared(Arc::new(Mutex::new(store)), NotWired, Some(path))
        .with_published_ids(secret.map(str::to_owned));
    (backend, project.id, dir)
}

#[test]
fn an_email_account_goes_out_keyed_in_every_listing() {
    let (backend, project, _dir) = served(Some(SECRET));
    let listed = backend.list_threads(project).expect("threads");
    let streamed = backend.subscribe_shell().expect("shell").snapshot.threads;
    for t in listed.iter().chain(&streamed) {
        assert_eq!(t.account_id, published_id(EMAIL, SECRET));
        assert_eq!(
            t.account_label, None,
            "a label holding an address stays here"
        );
        let wire = serde_json::to_string(t).expect("serializes");
        assert!(!wire.contains('@'), "{wire}");
    }
}

#[test]
fn with_no_secret_the_id_goes_out_as_private() {
    let (backend, project, _dir) = served(None);
    let t = &backend.list_threads(project).expect("threads")[0];
    assert_eq!(t.account_id, "private");
    assert!(!serde_json::to_string(t).expect("serializes").contains('@'));
}
