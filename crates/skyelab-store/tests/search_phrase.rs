//! #79: a multi-word search lists threads that hold the words written together first, and a word under four
//! letters must start a word, so `out of date` no longer finds `about`, `stdout` and `4 of 4`.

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
    store
        .search_threads(q, None, 50)
        .unwrap_or_else(|e| panic!("search {q:?} failed: {e:#}"))
        .into_iter()
        .map(|h| h.thread.id)
        .collect()
}

#[test]
fn the_phrase_comes_first_and_short_words_start_a_word() {
    let mut store = Store::open_in_memory().expect("store");
    let p = store.create_project("a", Path::new("/a")).expect("p").id;
    // In created order; each later one is at least as new, so recency alone would list them backwards.
    let titled = store
        .create_thread(&new(p, "Out of date lockfile"))
        .expect("t")
        .id;
    let phrase = store.create_thread(&new(p, "alpha")).expect("t").id;
    let inside = store.create_thread(&new(p, "beta")).expect("t").id;
    let apart = store.create_thread(&new(p, "gamma")).expect("t").id;
    let mid_phrase = store.create_thread(&new(p, "delta")).expect("t").id;
    prompt(&mut store, phrase, "the cache is out of date again");
    prompt(
        &mut store,
        inside,
        "about stdout, a set offset of files, 4 of 4, up to date",
    );
    prompt(&mut store, apart, "date: out of the box, one of us");
    // The phrase only inside a word (`about of date`), its words as words elsewhere: not a phrase match.
    prompt(&mut store, mid_phrase, "read about of date, then out");

    let hits = store
        .search_threads("out of date", None, 50)
        .expect("search");
    let order: Vec<i64> = hits.iter().map(|h| h.thread.id).collect();
    assert_eq!(
        order,
        [phrase, titled, mid_phrase, apart],
        "PHRASE_ORDER: phrase matches (message or title) first, then every word as a word, newest first; \
         `inside` holds `out` only inside words"
    );

    let first = &hits[0];
    let snippet = first
        .snippet
        .as_deref()
        .expect("a message match has a snippet");
    assert_eq!(snippet, "the cache is out of date again");
    let marked: Vec<&str> = first.marks.iter().map(|r| &snippet[r.clone()]).collect();
    assert_eq!(first.marks, [13..16, 17..19, 20..24], "MARKS: {marked:?}");
    for hit in &hits {
        let s = hit.snippet.as_deref().unwrap_or_default();
        for r in &hit.marks {
            let before = s[..r.start].chars().next_back();
            assert!(
                before.is_none_or(|c| !c.is_alphanumeric()),
                "MID_WORD_MARK: {:?} at {} in {s:?}",
                &s[r.clone()],
                r.start
            );
        }
    }
}

#[test]
fn one_and_two_letter_words_start_a_word_too() {
    let mut store = Store::open_in_memory().expect("store");
    let p = store.create_project("a", Path::new("/a")).expect("p").id;
    let inside = store.create_thread(&new(p, "alpha")).expect("t").id;
    let word = store.create_thread(&new(p, "beta")).expect("t").id;
    // `of` only inside words (a prefix, as in `offset`, starts a word and counts).
    prompt(&mut store, inside, "cut the proof profile");
    prompt(&mut store, word, "cut one of them");
    assert_eq!(
        ids(&store, "cut of"),
        [word],
        "SHORT_MID_WORD: `of` is only inside words in {inside}"
    );

    let cargo = store.create_thread(&new(p, "Cargo build")).expect("t").id;
    let go = store.create_thread(&new(p, "Go home")).expect("t").id;
    assert_eq!(
        ids(&store, "go"),
        [go],
        "TITLE_MID_WORD: `go` is only inside `Cargo` ({cargo})"
    );
}

#[test]
fn a_quoted_phrase_still_matches_as_written() {
    let mut store = Store::open_in_memory().expect("store");
    let p = store.create_project("a", Path::new("/a")).expect("p").id;
    let t = store.create_thread(&new(p, "alpha")).expect("t").id;
    prompt(&mut store, t, "the proof date moved");
    assert_eq!(
        ids(&store, "\"of date\""),
        [t],
        "QUOTED: inside `proof date`"
    );
    assert!(
        ids(&store, "of date").is_empty(),
        "unquoted `of` must start a word"
    );
}

#[test]
fn a_title_follows_the_same_word_start_rule() {
    let store = Store::open_in_memory().expect("store");
    let p = store.create_project("a", Path::new("/a")).expect("p").id;
    let word = store
        .create_thread(&new(p, "Fix the run loop"))
        .expect("t")
        .id;
    let _inside = store
        .create_thread(&new(p, "Prune old branches"))
        .expect("t")
        .id;
    let ids: Vec<i64> = store
        .search_threads("run", None, 50)
        .expect("search")
        .into_iter()
        .map(|h| h.thread.id)
        .collect();
    assert_eq!(ids, [word], "TITLE_MID_WORD: `run` must not match `Prune`");
}
