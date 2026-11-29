//! A word found only inside fenced code or a link target still shows, marked, in the search snippet.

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
    let h = store
        .search_threads(q, None, 5)
        .expect("search")
        .into_iter()
        .next()
        .expect("one hit");
    let snippet = h.snippet.expect("a snippet");
    let marked = h
        .marks
        .iter()
        .map(|r| snippet[r.clone()].to_owned())
        .collect();
    (snippet, marked)
}

#[test]
fn a_match_inside_fenced_code_is_shown_and_marked() {
    let (snippet, marked) = hit(
        "Here is the fix.\n\n```sh\necho zebracorn\n```\n",
        "zebracorn",
    );
    assert_eq!(marked, ["zebracorn"], "snippet lost the match: {snippet}");
}

#[test]
fn a_match_in_a_link_target_is_shown_and_marked() {
    let (snippet, marked) = hit(
        "See [the parser](src/zebra_parser.rs) for it.",
        "zebra_parser",
    );
    assert_eq!(
        marked,
        ["zebra_parser"],
        "snippet lost the match: {snippet}"
    );
}
