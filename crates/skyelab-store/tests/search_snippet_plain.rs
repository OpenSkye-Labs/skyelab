//! Issue #39: a search snippet reads as plain text (no table pipes, rules or link targets) and says where each
//! typed word sits in it, so the sidebar can mark the match.

use skyelab_store::{NewThread, Store};
use std::path::Path;

fn hit(body: &str, q: &str) -> (String, Vec<String>) {
    let mut store = Store::open_in_memory().expect("store");
    let p = store.create_project("a", Path::new("/a")).expect("p").id;
    let t = store
        .create_thread(&NewThread {
            project_id: p,
            title: "t",
            cwd: Path::new("/work"),
            account_id: "acme",
            status: "idle",
        })
        .expect("t")
        .id;
    let json = serde_json::to_string(body).expect("json");
    store.append_event(t, "prompt", &json).expect("append");
    let found = store.search_threads(q, None, 5).expect("search");
    let h = found.into_iter().next().expect("one hit");
    let snippet = h.snippet.expect("a snippet");
    let marked = h
        .marks
        .iter()
        .map(|r| snippet[r.clone()].to_owned())
        .collect();
    (snippet, marked)
}

#[test]
fn a_table_reads_as_plain_text() {
    let body = "It runs the script and checks the exit code and output:\n\n| Case | Expected result |\n|---|---|\n| Valid: zebra | exit 0 |\n";
    let (snippet, marked) = hit(body, "zebra");
    assert!(!snippet.contains('|'), "{snippet}");
    assert!(!snippet.contains("---"), "{snippet}");
    // The snippet starts a little before the match: the header row's last cell, then the matched row.
    assert!(
        snippet.contains("Expected result Valid: zebra, exit 0"),
        "{snippet}"
    );
    assert_eq!(marked, ["zebra"]);
}

#[test]
fn every_typed_word_is_marked_ignoring_case() {
    let (snippet, marked) = hit(
        "See [the parser](src/parser.rs) and **Parser** notes: `zebra` crossing.",
        "parser zebra",
    );
    assert!(!snippet.contains("src/parser.rs"), "{snippet}");
    assert!(!snippet.contains("**"), "{snippet}");
    assert_eq!(marked, ["parser", "Parser", "zebra"]);
}
