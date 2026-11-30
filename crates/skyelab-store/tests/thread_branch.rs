//! Schema 30 (#76): the branch a thread works on in its folder survives a reopen, is the thread's own (another
//! thread's record doesn't touch it) and doesn't reorder the sidebar.

use skyelab_store::{NewThread, Store};
use std::path::Path;

#[test]
fn each_thread_keeps_its_own_branch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("store.db");
    let store = Store::open(&path).expect("open");
    let p = store
        .create_project("demo", Path::new("/work/demo"))
        .expect("project");
    let new = |title| NewThread {
        project_id: p.id,
        title,
        cwd: Path::new("/work/demo"),
        account_id: "acme",
        status: "idle",
    };
    let a = store.create_thread(&new("a")).expect("a").id;
    let b = store.create_thread(&new("b")).expect("b").id;
    assert_eq!(store.thread(a).expect("read").expect("row").branch, None);
    store.set_thread_branch(a, "feature-a").expect("record a");
    let updated = store.thread(a).expect("read").expect("row").updated_at;
    std::thread::sleep(std::time::Duration::from_millis(5));
    store.set_thread_branch(b, "feature-b").expect("record b");
    store
        .set_thread_branch(a, "feature-a")
        .expect("record a again");
    drop(store);

    let store = Store::open(&path).expect("reopen");
    let rows = store.list_threads(p.id).expect("list");
    let branch = |id| {
        rows.iter()
            .find(|t| t.id == id)
            .and_then(|t| t.branch.clone())
    };
    assert_eq!(branch(a).as_deref(), Some("feature-a"));
    assert_eq!(branch(b).as_deref(), Some("feature-b"));
    let a_row = rows.iter().find(|t| t.id == a).expect("a listed");
    assert_eq!(
        a_row.updated_at, updated,
        "recording a branch doesn't reorder the sidebar"
    );
}
