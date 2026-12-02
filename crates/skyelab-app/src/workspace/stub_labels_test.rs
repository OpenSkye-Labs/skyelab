//! Acceptance (#184, an escape of #175/#178): at the reporter's windows (the default ~1940 pt with the tools panel at
//! its default width, 1100 and 900 pt) with real-length names and the context meter real Claude reports, no account
//! or folder label is cut to a stub ("● …", "…", "…tics"): each keeps `MIN_SHOWN` letters or shows its short form.

use super::side_chat::SideAsk;
use super::thread::ThreadViewEvent;
use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{fixture_named, open_thread, send, wait_until};
use crate::ui::dock::DockPlacement;
use crate::ui::shown_text::{self, is_stub};
use gpui::{VisualTestContext, px, size};

const BRANCH: &str = "feature/orbit-planner-export";

/// Every stub among the labels drawn this frame: all of them, every chip of both composers' rows and footers (#198:
/// a filter to the account and folder keys let the model chip's "Op…" through).
fn stubs(cx: &mut VisualTestContext) -> Vec<String> {
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    shown_text::keys()
        .into_iter()
        .flat_map(|k| shown_text::shown_at(&k).into_iter().map(move |(t, at)| (k.clone(), t, at)))
        .filter(|(_, t, _)| is_stub(t))
        .map(|(k, t, at)| format!("{k} drew {t:?} at {at:?}"))
        .collect()
}

/// A real-length name past the chip's cap.
#[gpui::test]
fn a_long_account_name_never_draws_a_stub(cx: &mut gpui::TestAppContext) {
    no_stubs("Claude long-account-name for the platform team", None, false, cx);
}

/// An everyday name.
#[gpui::test]
fn an_everyday_account_name_never_draws_a_stub(cx: &mut gpui::TestAppContext) {
    no_stubs("Claude (work laptop)", None, true, cx);
}

/// #198: a model name too long for the side chat's chip shows the provider's logo alone, never a cut name.
#[gpui::test]
fn a_long_model_name_never_draws_a_stub(cx: &mut gpui::TestAppContext) {
    no_stubs("Claude (work laptop)", Some("claude-sonnet-5-5-long-context-preview"), true, cx);
}

/// `model`: a picked model whose name is drawn as is (else the fixture's "Opus 5.5", a real Claude name's length).
/// `whole`: the name fits under the chip's cap, so every composer must draw it uncut (#236: "Claude…" has six
/// letters and passed the stub check while it hid which account it was).
fn no_stubs(account: &str, model: Option<&str>, whole: bool, cx: &mut gpui::TestAppContext) {
    {
        // A 13-letter project, as the reporter's.
        let mut f = fixture_named("orbit-planner");
        f.config.accounts[0].label = account.into();
        let (ws, thread, cx) = open_thread(&f, cx);
        cx.simulate_resize(size(px(1940.), px(1290.)));
        send(cx);
        wait_until(cx, "the parent's turn ends", |cx| {
            thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
        });
        let id = thread.read_with(cx, |t, _| t.thread.as_ref().map(|t| t.id)).expect("row");
        f.store.lock().expect("lock").set_thread_branch(id, BRANCH).expect("branch");
        thread.update(cx, |_, cx| cx.emit(ThreadViewEvent::Side(SideAsk::New(None))));
        wait_until(cx, "the side chat", |cx| ws.read_with(cx, |ws, _| ws.side_chats.len() == 1));
        let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
        // What real Claude reports after a turn (12% of 200k); the fake reports none unless asked.
        for view in [&thread, &side] {
            view.update(cx, |v, cx| {
                if let Some(m) = model {
                    v.composer.pick.model = Some(m.into());
                }
                v.context.tokens = Some(24_000);
                v.context.windows = vec![(None, 200_000)];
                cx.notify();
            });
        }
        ws.update(cx, |ws, cx| ws.refresh_sidebar(cx));
        let mut found = Vec::new();
        for w in [1940., 1100., 900.] {
            cx.simulate_resize(size(px(w), px(800.)));
            cx.run_until_parked();
            // The tools panel at its default width, as the reporter had it.
            super::side_chat_account_cut_test::resize_dock(&ws, px(291.), cx);
            // The side chat's tab shows, then Changes.
            ws.update_in(cx, |ws, window, cx| {
                let id = ws.side_chats[0].entity_id().into();
                if !ws.dock.read(cx).is_dock_open(DockPlacement::Right) {
                    ws.toggle(DockPlacement::Right, window, cx);
                }
                ws.dock.update(cx, |d, cx| d.select_panel(id, window, cx));
            });
            cx.run_until_parked();
            found.extend(stubs(cx).into_iter().map(|s| format!("{w} pt, side chat: {s}")));
            for id in [thread.entity_id(), side.entity_id()] {
                assert!(
                    !shown_text::shown(&format!("footer-context-text-{id}")).is_empty(),
                    "precondition: the composer {id:?} draws its context meter at {w} pt"
                );
            }
            // #236: a cut account is allowed only once everything else in its footer is at its short form.
            for id in [thread.entity_id(), side.entity_id()] {
                let Some(chip) = cx.debug_bounds(Box::leak(format!("footer-account-{id}").into_boxed_str())) else {
                    continue;
                };
                let cut: Vec<_> = shown_text::shown_at(&format!("account-name:{account}"))
                    .into_iter()
                    .filter(|(t, at)| whole && t != account && chip.contains(&at.center()))
                    .collect();
                let meter = shown_text::shown(&format!("footer-context-text-{id}"));
                // Only the thread's footer has a Changes button (a side chat leaves it out).
                let changes = id == thread.entity_id()
                    && shown_text::shown("button:footer-changes").iter().any(|(t, _)| t.contains("hange"));
                let roomy = changes
                    || meter.iter().any(|(t, _)| t.contains("context"))
                    || cx.debug_bounds(Box::leak(format!("footer-machine-{id}").into_boxed_str()))
                        .is_some_and(|b| b.size.width > px(48.));
                if !cut.is_empty() && roomy {
                    found.push(format!("{w} pt: CUT account chip {cut:?} while its footer keeps {meter:?} or a machine label"));
                }
            }
            let paths = shown_text::shown("status-path-text");
            assert!(!paths.is_empty(), "precondition: the status bar draws its path at {w} pt");
            for (text, _) in paths {
                assert!(
                    text == "orbit-planner",
                    "the status bar's folder at {w} pt drew {text:?}: it must be the folder's name"
                );
            }
            let names = shown_text::shown("model-name").len();
            assert!(
                model.is_none() || w > 900. || names < 2,
                "precondition: the long model name leaves the side chat's chip its logo alone at {w} pt ({names} drawn)"
            );
            assert!(
                w < 1940. || shown_text::keys().iter().any(|k| k.starts_with("row-branch:")),
                "precondition: the sidebar row shows its branch at {w} pt; drawn: {:?}",
                shown_text::keys()
            );
            cx.dispatch_action(OpenChanges);
            cx.run_until_parked();
            found.extend(stubs(cx).into_iter().map(|s| format!("{w} pt, Changes: {s}")));
        }
        assert!(found.is_empty(), "STUB with {account:?}:\n{}", found.join("\n"));
    }
}

/// #184's third stub: the Changes header cut a 13-letter folder from its start ("…tics"). Across the tools panel's
/// widths it shows the folder's whole name or none, and the heading's tooltip keeps the path.
#[gpui::test]
fn the_changes_header_shows_the_whole_folder_name_or_none(cx: &mut gpui::TestAppContext) {
    use super::changes::ChangesView;
    use gpui::{AppContext as _, IntoElement as _, point};
    super::env_harness::setup(cx);
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = dir.path().join("orbit-planner");
    std::fs::create_dir(&folder).expect("folder");
    let cx = cx.add_empty_window();
    let view = cx.update(|window, cx| {
        cx.new(|cx| ChangesView::new(folder.clone(), None, "app".into(), None, window, cx))
    });
    cx.run_until_parked();
    view.update(cx, |v, _| v.set_loaded(Default::default()));
    let mut whole = 0;
    for w in (200..=420).step_by(10) {
        shown_text::clear();
        cx.draw(point(px(0.), px(0.)), size(px(w as f32), px(400.)), |_, _| view.clone().into_any_element());
        let heading = cx.debug_bounds("changes-heading").expect("the heading");
        for (text, at) in shown_text::shown_at("changes-folder") {
            assert!(!is_stub(&text), "STUB: the Changes header drew {text:?} at {w} px");
            assert!(
                at.right() <= heading.right() + px(0.5),
                "CLIPPED: the folder name {text:?} at {w} px runs to {at:?}, past the heading {heading:?}"
            );
            assert!(!text.contains('…'), "CUT: the folder name {text:?} at {w} px is cut, not whole or gone");
            whole += 1;
        }
    }
    assert!(whole > 0, "precondition: a wide enough panel shows the folder name");
}
