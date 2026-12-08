//! Review of #351's fixes: a PR gh's search found by its body text still shows, Go to source lands on an image-only
//! reply's row with an earlier Find open, and only search-like `#` words go to GitHub. Its review: a search hit the
//! first list already holds still shows, a stash that fails to save keeps the quote's row, and Go to source shows the
//! quoted row itself.

use super::composer_menu::{ContextPick, MenuKind};
use super::timeline_focus_reveal_test::rooted_thread;
use super::timeline_smooth_follow_test::settle;
use crate::workspace::thread_find::{FindHost as _, FindInThread};
use crate::workspace::worktree_thread_test::{fixture, open_thread, wait_until};
use gpui::{ListOffset, TestAppContext, px};
use skyelab_agent::{Block, Event};
use std::path::Path;
use std::time::Duration;

/// A `#` thread whose repo has no PRs in its first list; gh's search answers with `search`.
fn searched<'a>(
    search: &str,
    cx: &'a mut TestAppContext,
) -> (
    crate::workspace::worktree_thread_test::Fixture,
    gpui::Entity<super::thread::ThreadView>,
    std::path::PathBuf,
    &'a mut gpui::VisualTestContext,
) {
    let mut f = fixture();
    let root = f.project.parent().expect("root").to_path_buf();
    let ok = std::process::Command::new("git")
        .args(["remote", "add", "origin", "https://github.com/acme/demo.git"])
        .current_dir(&f.project)
        .status()
        .expect("git")
        .success();
    assert!(ok);
    let gh = root.join("gh-acme");
    std::fs::create_dir_all(&gh).expect("mkdir");
    std::fs::write(gh.join("fake-login"), "octo").expect("login");
    std::fs::write(gh.join("hosts.yml"), "github.com:\n").expect("hosts");
    std::fs::write(gh.join("fake-prs.json"), "[]").expect("list");
    std::fs::write(gh.join("fake-prs-search.json"), search).expect("search");
    f.config.accounts[0].gh_config_dir = Some(gh.clone());
    let (_ws, thread, cx) = open_thread(&f, cx);
    let fake =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-git/tests/fixtures/fake-gh.sh");
    cx.update(|_, cx| cx.set_global(crate::workspace::GhBin(fake)));
    (f, thread, gh, cx)
}

#[gpui::test]
fn a_body_only_search_hit_shows(cx: &mut TestAppContext) {
    // gh matched "old" in the PR's body; its title holds none of it.
    let (_f, thread, _gh, cx) = searched(
        r#"[{"number":7,"title":"Release notes","url":"https://github.com/acme/demo/pull/7"}]"#,
        cx,
    );
    cx.simulate_keystrokes("# o l d");
    wait_until(cx, "BODY_HIT_SHOWN", |cx| {
        cx.executor().advance_clock(Duration::from_secs(1));
        thread.read_with(cx, |t, _| {
            let Some(m) = t.composer.menu.as_ref().filter(|m| m.kind == MenuKind::Context) else {
                return false;
            };
            let items = m.items.as_deref().cloned().unwrap_or_default();
            (m.rows.iter().filter_map(|&i| items.get(i)))
                .any(|i| matches!(i.context, Some(ContextPick::RepoPr { .. })))
        })
    });
}

#[gpui::test]
fn a_code_word_after_hash_is_never_searched(cx: &mut TestAppContext) {
    let (_f, thread, gh, cx) = searched("[]", cx);
    cx.simulate_keystrokes("# [ d e r i v e");
    wait_until(cx, "the # menu", |cx| {
        cx.executor().advance_clock(Duration::from_secs(1));
        thread.read_with(cx, |t, _| t.composer.menu.as_ref().is_some_and(|m| m.ranked.is_some()))
    });
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    let listed = std::fs::read_to_string(gh.join("fake-gh.list")).unwrap_or_default();
    assert!(!listed.contains("--search="), "CODE_WORD_SEARCHED: {listed}");
}

#[gpui::test]
fn go_to_source_lands_on_the_row_with_an_earlier_find_open(cx: &mut TestAppContext) {
    let (_f, view, cx) = rooted_thread(false, cx);
    let text = "![](shot.png)";
    let (ix, key) = view.update(cx, |v, cx| {
        v.push(
            &super::thread_model::Record::Agent(Event::Assistant {
                content: vec![Block::Text { text: text.into() }],
            }),
            cx,
        );
        let ix = v.own_list().item_count() - 1;
        for n in 0..60 {
            v.push(&super::thread_model::Record::Prompt(format!("later {n}")), cx);
        }
        (ix, v.items.key(ix))
    });
    // Find left open on an earlier query that matches.
    view.update_in(cx, |v, window, cx| {
        v.find_in_thread(&FindInThread, window, cx);
        let input = v.timeline.find.input.clone().expect("bar");
        input.update(cx, |i, cx| i.set_value("later 59", window, cx));
        v.find_query_changed(cx);
        assert!(!v.timeline.find.matches.is_empty(), "precondition");
    });
    let end = view.read_with(cx, |v, _| v.own_list().item_count() - 1);
    view.read_with(cx, |v, _| {
        v.own_list().scroll_to(ListOffset { item_ix: end, offset_in_item: px(0.) })
    });
    cx.update(|window, _| window.refresh());
    settle(cx);
    let top = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |v, _| v.own_list().logical_scroll_top().item_ix)
    };
    assert!(top(cx) > ix, "precondition: scrolled away");
    view.update_in(cx, |v, window, cx| {
        v.quote_reply(text, Some(String::new()), Some(key), window, cx)
    });
    let id = view.read_with(cx, |v, _| v.composer.contexts[0].id);
    view.update_in(cx, |v, window, cx| v.go_to_quote_source(id, window, cx));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert!(shown(&view, ix, cx), "ROW_NOT_REVEALED: top {} reply {ix}", top(cx));
}

/// Whether row `ix` is drawn inside the list's viewport (a jump to another row, row 0 say, leaves it out).
pub(super) fn shown(
    view: &gpui::Entity<super::thread::ThreadView>,
    ix: usize,
    cx: &mut gpui::VisualTestContext,
) -> bool {
    view.read_with(cx, |v, _| {
        let list = v.own_list();
        list.item_is_above_viewport(ix) == Some(false)
            && list.item_is_below_viewport(ix) == Some(false)
    })
}

/// gh's search returns a PR the first list already showed, matched by its body: the row shows for the query.
#[gpui::test]
fn a_search_hit_the_list_already_holds_shows(cx: &mut TestAppContext) {
    let pr = r#"[{"number":7,"title":"Release notes","url":"https://github.com/acme/demo/pull/7"}]"#;
    let (_f, thread, gh, cx) = searched(pr, cx);
    std::fs::write(gh.join("fake-prs.json"), pr).expect("list");
    cx.simulate_keystrokes("# o l d");
    wait_until(cx, "LISTED_HIT_DROPPED", |cx| {
        cx.executor().advance_clock(Duration::from_secs(1));
        thread.read_with(cx, |t, _| {
            let Some(m) = t.composer.menu.as_ref().filter(|m| m.kind == MenuKind::Context) else {
                return false;
            };
            let items = m.items.as_deref().cloned().unwrap_or_default();
            (m.rows.iter().filter_map(|&i| items.get(i)))
                .any(|i| matches!(i.context, Some(ContextPick::RepoPr { .. })))
        })
    });
}

/// A stash whose save fails puts the quote back with the row Go to source scrolls to.
#[gpui::test]
fn a_failed_stash_keeps_the_quotes_row(cx: &mut TestAppContext) {
    let (f, view, cx) = rooted_thread(false, cx);
    let text = "![](shot.png)";
    let key = view.update(cx, |v, cx| {
        v.push(
            &super::thread_model::Record::Agent(Event::Assistant {
                content: vec![Block::Text { text: text.into() }],
            }),
            cx,
        );
        v.items.key(v.own_list().item_count() - 1)
    });
    view.update_in(cx, |v, window, cx| {
        v.quote_reply(text, Some(String::new()), Some(key), window, cx)
    });
    // A poisoned lock: the save fails.
    let held = f.store.clone();
    let _ = std::thread::spawn(move || {
        let _guard = held.lock().expect("lock");
        panic!("poison the store");
    })
    .join();
    view.update_in(cx, |v, window, cx| {
        v.stash_prompt(&super::composer_stash::StashPrompt, window, cx)
    });
    cx.run_until_parked();
    let row = view.read_with(cx, |v, _| v.composer.contexts.first().map(|c| c.row));
    assert_eq!(row, Some(Some(key)), "ROLLBACK_LOST_ROW");
}
