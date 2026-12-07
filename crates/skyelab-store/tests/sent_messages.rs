//! #326: each send's chips are kept with its thread, by its text and which send of that text it was.

use skyelab_store::{NewThread, SentImage, SentMessage, Store};
use std::path::Path;

fn thread(s: &Store) -> i64 {
    let p = s.create_project("p", Path::new("/tmp/p")).expect("project");
    s.create_thread(&NewThread {
        project_id: p.id,
        title: "t",
        cwd: Path::new("/tmp/p"),
        account_id: "a",
        status: "idle",
    })
    .expect("thread")
    .id
}

fn message(nth: i64, meta: &str) -> SentMessage {
    SentMessage {
        shown: String::new(),
        nth,
        meta: meta.into(),
    }
}

#[test]
fn sends_keep_their_chips_apart_and_a_resave_replaces_its_own() {
    let s = Store::open_in_memory().expect("store");
    let id = thread(&s);
    s.save_sent_message(id, &message(0, "first")).expect("save");
    s.save_sent_message(id, &message(1, "second"))
        .expect("save");
    s.save_sent_message(id, &message(0, "first again"))
        .expect("save");
    let kept: Vec<(i64, String)> = (s.sent_messages(id).expect("read").into_iter())
        .map(|m| (m.nth, m.meta))
        .collect();
    assert_eq!(kept, [(1, "second".into()), (0, "first again".into())]);
    s.save_sent_images(
        id,
        &[SentImage {
            shown: String::new(),
            nth: Some(1),
            name: "a.png".into(),
            data: vec![1],
            saved_at: 0,
        }],
    )
    .expect("save");
    assert_eq!(s.sent_images(id).expect("read")[0].nth, Some(1));
    s.delete_thread(id).expect("delete");
    assert!(
        s.sent_messages(id).expect("read").is_empty(),
        "gone with the thread"
    );
}

#[test]
fn images_kept_before_v33_still_read_first_with_no_send_number() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("store.db");
    let id = thread(&Store::open(&path).expect("store"));
    let raw = rusqlite::Connection::open(&path).expect("raw");
    raw.execute(
        "INSERT INTO sent_images (thread_id, shown, name, data, created_at) VALUES (?1, 'x\n\nAttached: old.png', 'old.png', x'01', 5)",
        [id],
    )
    .expect("an old row");
    drop(raw);
    let s = Store::open(&path).expect("store");
    let new = SentImage {
        shown: "x".into(),
        nth: Some(0),
        name: "new.png".into(),
        data: vec![2],
        saved_at: 0,
    };
    s.save_sent_images(id, &[new]).expect("save");
    let read: Vec<(String, Option<i64>)> = (s.sent_images(id).expect("read").into_iter())
        .map(|i| (i.name, i.nth))
        .collect();
    assert_eq!(
        read,
        [("old.png".into(), None), ("new.png".into(), Some(0))]
    );
}

#[test]
fn a_send_number_counts_stored_prompts_and_steers_of_that_text_only() {
    let mut s = Store::open_in_memory().expect("store");
    let id = thread(&s);
    let prompt = |t: &str| serde_json::Value::String(t.into()).to_string();
    assert_eq!(s.sent_nth(id, "go").expect("count"), 0, "none stored yet");
    s.append_event(id, "prompt", &prompt("go")).expect("append");
    assert_eq!(s.sent_nth(id, "go").expect("count"), 0);
    s.append_event(id, "prompt", &prompt("other"))
        .expect("append");
    s.append_event(id, "steer", &prompt("go")).expect("append");
    assert_eq!(
        s.sent_nth(id, "go").expect("count"),
        1,
        "the steer is the second send of it"
    );
}

#[test]
fn the_bound_holds_over_both_file_tables_oldest_table_first() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("store.db");
    let id = thread(&Store::open(&path).expect("store"));
    let raw = rusqlite::Connection::open(&path).expect("raw");
    raw.execute(
        "INSERT INTO sent_images (thread_id, shown, name, data, created_at) VALUES (?1, 'x', 'old.png', zeroblob(100), 1)",
        [id],
    )
    .expect("an old row");
    drop(raw);
    let s = Store::open(&path).expect("store");
    let file = |name: &str| SentImage {
        shown: "y".into(),
        nth: Some(0),
        name: name.into(),
        data: vec![1; 100],
        saved_at: 0,
    };
    s.save_sent_images(id, &[file("a.png"), file("b.png")])
        .expect("save");
    s.trim_sent_images(200).expect("trim");
    let names: Vec<String> = (s.sent_images(id).expect("read").into_iter())
        .map(|i| i.name)
        .collect();
    assert_eq!(
        names,
        ["a.png", "b.png"],
        "the older table's row went first"
    );
}

/// The older table is trimmed first: a pass over the newer table first could free enough to keep an old row while a
/// newer one went.
#[test]
fn an_old_row_goes_before_a_newer_tables_row() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("store.db");
    let id = thread(&Store::open(&path).expect("store"));
    let raw = rusqlite::Connection::open(&path).expect("raw");
    raw.execute(
        "INSERT INTO sent_images (thread_id, shown, name, data, created_at) VALUES (?1, 'x', 'old.png', zeroblob(40), 1)",
        [id],
    )
    .expect("an old row");
    drop(raw);
    let s = Store::open(&path).expect("store");
    let file = |name: &str, n: usize| SentImage {
        shown: "y".into(),
        nth: Some(0),
        name: name.into(),
        data: vec![1; n],
        saved_at: 0,
    };
    s.save_sent_images(id, &[file("a.png", 100), file("b.png", 200)])
        .expect("save");
    s.trim_sent_images(250).expect("trim");
    let names: Vec<String> = (s.sent_images(id).expect("read").into_iter())
        .map(|i| i.name)
        .collect();
    assert_eq!(
        names,
        ["b.png"],
        "the old row went first, then the oldest new one"
    );
}
