//! A deleted thread's sent images leave no bytes behind in the database files (secure_delete, #252).

use skyelab_store::{NewThread, SentImage, Store};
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

/// Every file of the store (the database and any journal or WAL beside it), concatenated.
fn store_bytes(dir: &Path) -> Vec<u8> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).expect("read dir") {
        all.extend(std::fs::read(entry.expect("entry").path()).expect("read file"));
    }
    all
}

#[test]
fn deleting_a_thread_overwrites_its_image_bytes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("store.db");
    let marker: Vec<u8> = b"SECRET-SCREENSHOT-BYTES-".repeat(400);
    {
        let s = Store::open(&db).expect("store");
        let id = thread(&s);
        s.save_sent_images(
            id,
            &[SentImage {
                shown: "look".into(),
                nth: None,
                name: "shot.png".into(),
                data: marker.clone(),
                saved_at: 0,
            }],
        )
        .expect("save");
        assert_eq!(s.sent_images(id).expect("read").len(), 1);
        s.delete_thread(id).expect("delete");
        assert!(
            s.sent_images(id).expect("read").is_empty(),
            "cascade removed the rows"
        );
    }
    let bytes = store_bytes(dir.path());
    let needle = &marker[..48];
    assert!(
        !bytes.windows(needle.len()).any(|w| w == needle),
        "a deleted thread's image bytes are still in the database files"
    );
}
