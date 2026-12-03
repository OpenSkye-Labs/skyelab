//! #251 item 3 (left open by #257): once the thread's branch has a pull request, the Changes tab's header names it by
//! its title, read with the folder's account's gh (fake gh: `fake-pr.json`, signed in by `hosts.yml`).

use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use crate::ui::shown_text;
use gpui::TestAppContext;
use std::path::Path;

const URL: &str = "https://github.com/acme/demo/pull/42";
const TITLE: &str = "Parse nested lists in the importer";

/// The whole title, or a readable cut of it (the panel's width decides).
fn of_title(drawn: &str) -> bool {
    drawn == TITLE
        || drawn.strip_suffix('…').is_some_and(|p| TITLE.starts_with(p) && !shown_text::is_stub(drawn))
}

#[gpui::test]
fn the_header_shows_the_branch_prs_title(cx: &mut TestAppContext) {
    let mut f = fixture();
    let gh_dir = f.project.parent().expect("parent").join("gh-acme");
    std::fs::create_dir_all(&gh_dir).expect("mkdir");
    std::fs::write(gh_dir.join("hosts.yml"), "github.com:\n").expect("hosts");
    std::fs::write(gh_dir.join("fake-login"), "octo").expect("login");
    std::fs::write(
        gh_dir.join("fake-pr.json"),
        format!(r#"{{"state":"OPEN","isDraft":false,"title":"{TITLE}","statusCheckRollup":[]}}"#),
    )
    .expect("pr");
    f.config.accounts[0].gh_config_dir = Some(gh_dir.clone());
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(gpui::size(gpui::px(1940.), gpui::px(1290.)));
    let fake_gh = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-git/tests/fixtures/fake-gh.sh");
    cx.update(|_, cx| cx.set_global(super::GhBin(fake_gh)));
    send(cx);
    wait_until(cx, "thread row", |cx| thread.read_with(cx, |t, _| t.thread.is_some()));
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    let titles = || -> Vec<String> { shown_text::shown("changes-title").into_iter().map(|(t, _)| t).collect() };
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(titles().is_empty(), "no PR yet: no title, got {:?}", titles());

    // The branch gets a PR (as Open PR or a linked PR does), then the workspace reads it.
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().map(|t| t.id).expect("row"));
    f.store.lock().expect("lock").set_thread_pr_url(id, Some(URL)).expect("link");
    thread.update(cx, |t, cx| t.set_pr_url(Some(URL.into()), cx));
    ws.update(cx, |ws, cx| ws.load_threads(cx));
    wait_until(cx, "the PR read", |cx| {
        cx.update(|_, cx| super::pr_watch::PrStatuses::view(cx, id, URL).is_some())
    });
    cx.run_until_parked();
    assert!(
        titles().iter().any(|t| of_title(t)),
        "NO_TITLE: the Changes header drew {:?}, not the branch's PR title",
        titles()
    );

    // A read that brings the same title (every open PR is read again every few minutes) leaves the diff alone.
    let reads = || std::fs::read_to_string(gh_dir.join("fake-gh.prview")).map_or(0, |t| t.lines().count());
    let before = reads();
    cx.update(|_, cx| {
        if let Some(e) = cx.global_mut::<super::pr_watch::PrStatuses>().0.get_mut(&id) {
            e.checked_ms = 0;
        }
    });
    shown_text::clear();
    ws.update(cx, |ws, cx| ws.poll_prs(true, cx));
    wait_until(cx, "the second PR read", |_| reads() > before);
    cx.run_until_parked();
    assert!(
        shown_text::shown("button:change-scope").is_empty(),
        "REDRAW: a PR read that changed nothing redrew the Changes tab"
    );

    // At 1100 pt with the panel docked narrow, a long title gives way: the scope picker keeps its whole label, and
    // the title keeps its readable first letters or goes. The live check saw the picker squeezed to a bare caret.
    cx.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(800.)));
    for width in [280., 320., 360., 400., 440.] {
        ws.update_in(cx, |ws, window, cx| {
            ws.dock.update(cx, |dock, cx| {
                dock.set_dock_size(crate::ui::dock::DockPlacement::Right, gpui::px(width), window, cx)
            })
        });
        shown_text::clear();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let picker = shown_text::shown("button:change-scope");
        let whole = picker.first().map(|(_, w)| *w);
        assert!(
            picker.iter().map(|(t, _)| t.as_str()).eq(["Working tree"]) && whole.is_some_and(|w| w > gpui::px(60.)),
            "SQUEEZED at a {width} pt panel: the scope picker drew {picker:?} beside the PR title"
        );
        let stubs: Vec<String> = titles().into_iter().filter(|t| !t.is_empty() && !of_title(t)).collect();
        assert!(stubs.is_empty(), "STUB at a {width} pt panel: the PR title drew {stubs:?}");
    }

    // Unlinked (the details card's Unlink, or a relink elsewhere): the tab redraws without its old title, though no PR
    // read lands for an unlinked thread.
    shown_text::clear();
    thread.update(cx, |t, cx| t.set_pr_url(None, cx));
    cx.run_until_parked();
    assert!(
        !shown_text::shown("button:change-scope").is_empty(),
        "STALE: the Changes tab didn't redraw when the PR link went"
    );
    assert!(titles().is_empty(), "STALE: the header still draws {:?} after the unlink", titles());
}
