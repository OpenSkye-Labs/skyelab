//! #79 guard: the word-start rule is only for words under four letters. Longer words and quoted text still match
//! inside a word, and a single word finds every thread that holds it.

use std::path::Path;

use skyelab_store::{NewThread, Store};

fn new(project_id: i64, title: &str) -> NewThread<'_> {
    NewThread {
        project_id,
        title,
        cwd: Path::new("/work"),
        account_id: "acme",
        status: "idle",
    }
}

fn prompt(store: &mut Store, thread: i64, text: &str) {
    let json = serde_json::to_string(text).expect("json string");
    store.append_event(thread, "prompt", &json).expect("append");
}

fn ids(store: &Store, q: &str) -> Vec<i64> {
    let mut ids: Vec<i64> = store
        .search_threads(q, None, 50)
        .unwrap_or_else(|e| panic!("search {q:?} failed: {e:#}"))
        .into_iter()
        .map(|h| h.thread.id)
        .collect();
    ids.sort();
    ids
}

#[test]
fn long_words_and_quotes_still_match_inside_words() {
    let mut store = Store::open_in_memory().expect("store");
    let p = store.create_project("a", Path::new("/a")).expect("p").id;
    let update = store.create_thread(&new(p, "alpha")).expect("t").id;
    let stdout = store.create_thread(&new(p, "beta")).expect("t").id;
    let zebra = store.create_thread(&new(p, "gamma")).expect("t").id;
    prompt(&mut store, update, "please update the lockfile");
    prompt(&mut store, stdout, "read the stdout of the build");
    prompt(&mut store, zebra, "a zebra and the zebras");

    assert_eq!(
        ids(&store, "date"),
        [update],
        "LONG_MID_WORD: four letters match inside a word"
    );
    assert_eq!(ids(&store, "zebra"), [zebra]);
    assert_eq!(
        ids(&store, "\"out\""),
        [stdout],
        "QUOTED: quoted text matches as written"
    );
    assert!(
        ids(&store, "out").is_empty(),
        "SHORT_MID_WORD: `out` is only inside `stdout`"
    );
    assert_eq!(ids(&store, "the build"), [stdout]);
}
