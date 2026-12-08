//! #351, the follow-ups to #349's mentions and Cite: `#` searches the repo's pull requests past the first list (with
//! the account's own gh), a repo-only PR chip reads apart from a thread's, a restored whole-reply quote keeps its
//! source, a long quote keeps its comment in the sent bubble, and Go to source lands on a reply with no text.

use super::composer_context::ChipKind;
use super::composer_menu::{ContextPick, MenuKind};
use super::sent_message::{SentContext, SentMessage, SentMeta, chips_of};
use super::timeline_focus_reveal_test::rooted_thread;
use super::timeline_smooth_follow_test::settle;
use crate::workspace::worktree_thread_test::{fixture, open_thread, wait_until};
use gpui::{ListOffset, TestAppContext, px};
use skyelab_agent::{Block, Event};
use std::path::Path;
use std::time::Duration;

/// `#` finds a PR the first list doesn't hold by asking gh to search for the typed text, under the account's gh; the
/// chip it adds reads `owner/repo#N`, apart from a thread's `PR #N`.
#[gpui::test]
fn hash_searches_past_the_first_list_and_the_chip_names_the_repo(cx: &mut TestAppContext) {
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
    std::fs::write(
        gh.join("fake-prs.json"),
        r#"[{"number":41,"title":"Fix the flaky watch","url":"https://github.com/acme/demo/pull/41"}]"#,
    )
    .expect("fixture");
    // Only a `--search` call answers with it: the first list never holds #7.
    std::fs::write(
        gh.join("fake-prs-search.json"),
        r#"[{"number":7,"title":"Old release notes","url":"https://github.com/acme/demo/pull/7"},
            {"number":9,"title":"Old elsewhere","url":"https://github.com/evil/other/pull/9"}]"#,
    )
    .expect("search fixture");
    f.config.accounts[0].gh_config_dir = Some(gh.clone());
    let (_ws, thread, cx) = open_thread(&f, cx);
    let fake =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-git/tests/fixtures/fake-gh.sh");
    cx.update(|_, cx| cx.set_global(crate::workspace::GhBin(fake)));

    cx.simulate_keystrokes("# o l d");
    cx.executor().advance_clock(Duration::from_secs(1));
    let found = |cx: &mut gpui::VisualTestContext| {
        thread.read_with(cx, |t, _| {
            let Some(m) = t.composer.menu.as_ref().filter(|m| m.kind == MenuKind::Context) else {
                return Vec::new();
            };
            let items = m.items.as_deref().cloned().unwrap_or_default();
            (m.rows.iter())
                .filter_map(|&i| items.get(i))
                .filter(|i| matches!(i.context, Some(ContextPick::RepoPr { .. })))
                .map(|i| i.label.clone())
                .collect::<Vec<_>>()
        })
    };
    wait_until(cx, "the searched PR row", |cx| {
        cx.executor().advance_clock(Duration::from_secs(1));
        !found(cx).is_empty()
    });
    assert_eq!(found(cx), ["PR #7 · Old release notes"], "NO_SEARCH_ROW (or another repo's row)");
    let listed = std::fs::read_to_string(gh.join("fake-gh.list")).unwrap_or_default();
    assert!(
        listed.lines().any(|l| l.contains("--search=old") && l.contains("github.com/acme/demo")),
        "the search ran under acme's gh: {listed}"
    );

    cx.simulate_keystrokes("enter");
    wait_until(cx, "the PR chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.contexts.len() == 1)
    });
    let chip = thread.read_with(cx, |t, _| t.composer.contexts[0].clone());
    assert_eq!(chip.kind, ChipKind::PullRequest);
    assert_eq!(chip.label.as_ref(), "acme/demo#7", "REPO_CHIP_READS_LIKE_A_THREAD_CHIP");
    assert_eq!(chip.thread, None);
    let prompt = thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
    assert!(!prompt.contains("#old"), "TYPED_TOKEN_LEFT: {prompt:?}");
}

/// A whole-reply quote stashed and restored keeps the text Go to source searches for.
#[gpui::test]
fn a_restored_quote_keeps_its_source(cx: &mut TestAppContext) {
    use super::threads_test::{
        fixture, open_workspace, project_thread, setup, type_and_send, wait_done,
    };
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        let source = Some("Summary\nThe body".to_owned());
        t.quote_text("## Summary\n\nThe **body**", source, window, cx);
    });
    cx.run_until_parked();
    thread.update_in(cx, |t, window, cx| {
        t.stash_prompt(&super::composer_stash::StashPrompt, window, cx)
    });
    let owner = || {
        let s = f.store.lock().expect("store");
        let rows = s.drafts_with_prefix("stash:").expect("list");
        rows.first().map(|d| d.owner.clone())
    };
    super::threads_test::wait_until(cx, "stashed", |_| owner().is_some());
    let owner = owner().expect("stashed");
    thread.update_in(cx, |t, window, cx| t.restore_stash(owner, window, cx));
    super::threads_test::wait_until(cx, "restored", |cx| {
        thread.read_with(cx, |t, _| t.composer.contexts.len() == 1)
    });
    let back = thread.read_with(cx, |t, _| t.composer.contexts[0].source.clone());
    assert_eq!(back.as_deref(), Some("Summary\nThe body"), "STASH_LOST_SOURCE");
}

/// A quote past the bubble's 4,000-character preview still shows its comment.
#[test]
fn a_long_quote_keeps_its_comment_in_the_bubble() {
    let sent = SentMessage {
        meta: Some(SentMeta {
            body: String::new(),
            contexts: vec![SentContext {
                kind: ChipKind::Quote,
                label: "x".into(),
                text: "x".repeat(5000),
                thread: None,
                comment: "why".into(),
            }],
            files: Vec::new(),
        }),
        ..Default::default()
    };
    let text = chips_of(&sent)[0].preview.clone().expect("preview");
    assert!(text.ends_with("Comment: why"), "COMMENT_LOST: …{}", &text[text.len() - 20..]);
    assert!(text.chars().count() < 4100, "the quote is clipped: {}", text.chars().count());
}

/// A quote and its comment each short enough to show whole say nothing is cut, though together they pass the
/// preview's length; a long quote says it is.
#[test]
fn the_cut_note_shows_only_when_a_part_is_cut() {
    let cut = |quote: usize, comment: usize| {
        let sent = SentMessage {
            meta: Some(SentMeta {
                body: String::new(),
                contexts: vec![SentContext {
                    kind: ChipKind::Quote,
                    label: "x".into(),
                    text: "x".repeat(quote),
                    thread: None,
                    comment: "y".repeat(comment),
                }],
                files: Vec::new(),
            }),
            ..Default::default()
        };
        chips_of(&sent)[0].cut
    };
    assert!(!cut(3000, 2000), "CUT_NOTE_WHEN_WHOLE");
    assert!(cut(5000, 10));
    assert!(cut(10, 5000));
}

/// Go to source on a quote of a reply with no searchable text (an image alone) scrolls to that reply's row.
#[gpui::test]
fn go_to_source_on_an_image_only_reply_lands_on_its_row(cx: &mut TestAppContext) {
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
    let end = view.read_with(cx, |v, _| v.own_list().item_count() - 1);
    view.read_with(cx, |v, _| {
        v.own_list().scroll_to(ListOffset { item_ix: end, offset_in_item: px(0.) })
    });
    cx.update(|window, _| window.refresh());
    settle(cx);
    let top = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |v, _| v.own_list().logical_scroll_top().item_ix)
    };
    assert!(top(cx) > ix, "precondition: the reply is scrolled away");
    // The reply's menu, as a right-click opens it: Quote into composer.
    view.update_in(cx, |v, window, cx| {
        v.open_message_menu(true, text.into(), gpui::point(px(20.), px(20.)), key, window, cx)
    });
    settle(cx);
    cx.simulate_keystrokes("down down down enter");
    settle(cx);
    let chip = view
        .read_with(cx, |v, _| v.composer.contexts.first().cloned())
        .expect("quote chip");
    assert_eq!(chip.row, Some(key));
    view.update_in(cx, |v, window, cx| v.go_to_quote_source(chip.id, window, cx));
    cx.update(|window, _| window.refresh());
    settle(cx);
    let shown = super::mentions_followups_review_test::shown(&view, ix, cx);
    assert!(shown, "ROW_NOT_REVEALED: top {} reply {ix}", top(cx));
}
