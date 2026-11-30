//! A short word must start a word, and that check folds any case, not only ASCII (review of #79).

use skyelab_store::{NewThread, Store};
use std::path::Path;

#[test]
fn a_short_word_with_accented_capitals_is_still_found_in_a_message() {
    let mut store = Store::open_in_memory().expect("store");
    let p = store.create_project("a", Path::new("/a")).expect("p").id;
    let t = store
        .create_thread(&NewThread {
            project_id: p,
            title: "alpha",
            cwd: Path::new("/work"),
            account_id: "acme",
            status: "idle",
        })
        .expect("t")
        .id;
    let json = serde_json::to_string("ÉTÉ indien").expect("json");
    store.append_event(t, "prompt", &json).expect("append");
    let ids: Vec<i64> = store
        .search_threads("été", None, 50)
        .expect("search")
        .into_iter()
        .map(|h| h.thread.id)
        .collect();
    assert_eq!(
        ids,
        [t],
        "UNICODE_CASE_LOST: `été` must match `ÉTÉ` in a message"
    );
}
