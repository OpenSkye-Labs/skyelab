//! #348: a fork keeps the chips and files of the sends it copies, and only those.

use skyelab_store::{NewThread, SentImage, SentMessage, Store};
use std::path::Path;

fn file(shown: &str, nth: Option<i64>, name: &str) -> SentImage {
    SentImage {
        shown: shown.into(),
        nth,
        name: name.into(),
        data: vec![1],
        saved_at: 0,
    }
}

#[test]
fn a_fork_keeps_the_copied_sends_chips_and_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("store.db");
    let mut s = Store::open(&path).expect("store");
    let p = s.create_project("p", Path::new("/tmp/p")).expect("project");
    let new = NewThread {
        project_id: p.id,
        title: "t",
        cwd: Path::new("/tmp/p"),
        account_id: "a",
        status: "idle",
    };
    let id = s.create_thread(&new).expect("thread").id;
    let prompt = |t: &str| serde_json::Value::String(t.into()).to_string();
    s.append_event(id, "prompt", &prompt("old"))
        .expect("append");
    s.append_event(id, "prompt", &prompt("")).expect("append");
    s.append_event(id, "prompt", &prompt("")).expect("append");
    let message = |nth: i64, meta: &str| SentMessage {
        shown: String::new(),
        nth,
        meta: meta.into(),
    };
    s.save_sent_message(id, &message(0, "first")).expect("save");
    s.save_sent_message(id, &message(1, "second"))
        .expect("save");
    s.save_sent_images(
        id,
        &[file("", Some(0), "a.txt"), file("", Some(1), "b.txt")],
    )
    .expect("save");
    let raw = rusqlite::Connection::open(&path).expect("raw");
    raw.execute(
        "INSERT INTO sent_images (thread_id, shown, name, data, created_at) VALUES (?1, 'old', 'old.png', x'01', 5)",
        [id],
    )
    .expect("a row from before v33");
    drop(raw);
    let events = s.events_since(id, 0).expect("events");
    let fork = s
        .create_fork(&new, id, "ctx", &events[..2])
        .expect("fork")
        .id;
    let messages: Vec<(i64, String)> = (s.sent_messages(fork).expect("read").into_iter())
        .map(|m| (m.nth, m.meta))
        .collect();
    assert_eq!(
        messages,
        [(0, "first".into())],
        "MISSING or EXTRA: the copied send's chips only"
    );
    let files: Vec<(String, Option<i64>)> = (s.sent_images(fork).expect("read").into_iter())
        .map(|f| (f.name, f.nth))
        .collect();
    assert_eq!(files, [("old.png".into(), None), ("a.txt".into(), Some(0))]);
    assert_eq!(
        s.sent_messages(id).expect("read").len(),
        2,
        "the source keeps its own"
    );
}
