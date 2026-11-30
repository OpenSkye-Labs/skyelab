//! #79: the sidebar's search lists a thread holding the typed phrase above a newer one holding the words apart,
//! and its live title check follows the store's rule (a short word starts a word).

use super::manage_harness::rig;
use super::threads_test::wait_until;
use gpui::TestAppContext;

#[gpui::test]
fn the_sidebar_lists_phrase_matches_first(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let phrase = r.thread("alpha", cx);
    let apart = r.thread("beta", cx);
    r.thread("Prune old branches", cx);
    let run = r.thread("Fix the run loop", cx);
    {
        let mut store = r.f.store.lock().expect("lock");
        for (id, text) in [
            (phrase, "the cache is out of date"),
            (apart, "date: out of the box, one of us"),
        ] {
            let json = serde_json::to_string(text).expect("json");
            store.append_event(id, "prompt", &json).expect("append");
        }
    }
    r.reload(cx);
    let ws = r.ws.clone();
    let search = |q: &'static str, cx: &mut gpui::VisualTestContext| {
        ws.update(cx, |ws, cx| ws.search_threads(q.into(), cx));
        wait_until(cx, "the store search answered", |cx| {
            ws.read_with(cx, |ws, _| {
                ws.thread_search
                    .as_ref()
                    .is_some_and(|(q2, hits)| q2 == q && hits.is_some())
            })
        });
    };
    search("out of date", cx);
    assert_eq!(
        r.listed(cx),
        ["alpha", "beta"],
        "PHRASE_FIRST: the phrase's thread lists above the newer one"
    );
    search("run", cx);
    assert_eq!(
        r.listed(cx),
        ["Fix the run loop"],
        "TITLE_MID_WORD: `run` is only inside `Prune` ({run})"
    );
}
