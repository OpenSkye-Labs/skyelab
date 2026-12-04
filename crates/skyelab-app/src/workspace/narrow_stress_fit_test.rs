//! Text-overflow ratchet (#104, #122, #155, #156, #163, PR #150): every main surface at once, in a narrow window,
//! with every name as long as real ones get. Each fix before this had its own fit test with its own short data, so
//! the next surface (or the next long name) broke the same way. A new surface or a new name goes in here.
//!
//! Checks, horizontally (lists scroll vertically on purpose):
//! - every observed node (`.test_support()`: kit controls, labelled nodes) lies inside its nearest observed
//!   ancestor and inside the window;
//! - no named node is squeezed under 4 px wide;
//! - every `shown_text` label draws its text no wider than its own box, and that box is inside the window;
//! - no `shown_text` label (the account badge's name among them) is cut to a stub: fewer than `MIN_SHOWN` letters
//!   ("● …", "…tics", #184). A label that can't keep them shows its short form.

use super::changes_model_test::git;
use super::changes_names_fit_test::shown_fitting;
use super::files::OpenFileTree;
use super::layout::ToggleRightPanel;
use super::shown_text;
use super::thread_worktree::OpenChanges;
use super::*;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{Bounds, Pixels, px, size};

const MACHINE: &str = "On a-rather-long-machine-name-from-the-build-lab";
const ACCOUNT: &str = "Claude long-account-name for the platform team";
const PROJECT: &str = "a-rather-long-project-name-from-the-monorepo";
const BRANCH: &str = "feature/a-very-long-branch-name-that-keeps-going-past-the-chip";
const TITLE: &str = "Explain the parser's error recovery and how it resyncs after a bad token in nested blocks";
const STORE_ERROR: &str = "could not write the thread store: disk I/O error while saving the latest turn of \
                           the conversation, so the next send retries it";
const DEEP_FILE: &str = "src/an-unusually-long-folder-name/another-long-folder-name/\
                         a_file_with_a_very_long_name_indeed_for_this_test.rs";

/// Labels the stub rule (#184) doesn't hold yet, with the issue that fixes them. Drop an entry once its fix lands;
/// the rule then holds for it too (dock tab titles: #188's 80 px floor).
const STUB_GAPS: &[(&str, u32)] = &[];

fn slack() -> Pixels {
    px(0.5)
}

fn outside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.left() + slack() < outer.left() || inner.right() > outer.right() + slack()
}

fn name(s: &ElementSnapshot) -> String {
    format!("{:?} {:?} at {:?}", s.role(), s.label(), s.path().last())
}

/// Every place a drawn node leaves its container or the window, and every name and label key drawn.
fn escapes(cx: &mut VisualTestContext) -> (Vec<String>, Vec<String>) {
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let (nodes, window) = cx.update(|window, _| {
        (
            snapshots(window),
            Bounds::new(gpui::point(px(0.), px(0.)), window.viewport_size()),
        )
    });
    let shown: Vec<_> = nodes
        .iter()
        .filter(|s| s.visible() && !s.hidden() && s.bounds().size.width > px(0.))
        .collect();
    let mut found = Vec::new();
    let mut drawn: Vec<String> = shown
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    // A named control squeezed to nothing (#150's checkout drew 0 px wide) is as unreadable as one cut off.
    for node in nodes.iter().filter(|s| {
        !s.hidden()
            && s.label().is_some()
            && s.bounds().size.height > px(0.)
            && s.bounds().size.width < px(4.)
            && s.bounds().top() < window.bottom()
    }) {
        found.push(format!("SQUEEZED: {} is {:?}", name(node), node.bounds()));
    }
    for node in &shown {
        if outside(node.bounds(), window) {
            found.push(format!("WINDOW: {} is {:?}", name(node), node.bounds()));
            continue;
        }
        let parent = shown
            .iter()
            .filter(|p| p.path().len() < node.path().len() && node.path().starts_with(p.path()))
            .max_by_key(|p| p.path().len());
        if let Some(parent) = parent
            && outside(node.bounds(), parent.bounds())
        {
            found.push(format!(
                "PARENT: {} is {:?}, outside {} {:?}",
                name(node),
                node.bounds(),
                name(parent),
                parent.bounds()
            ));
        }
    }
    for key in shown_text::keys() {
        let Some(own) = cx.debug_bounds(Box::leak(key.clone().into_boxed_str())) else {
            continue;
        };
        // A label hidden on purpose (a folder head that wrapped out of its one-line box, #184) shows nothing.
        if own.size.width <= px(0.) || shown_text::shown(&key).is_empty() {
            continue;
        }
        if outside(own, window) {
            found.push(format!("WINDOW: label {key} is {own:?}"));
        }
        // Panics with OVERFLOWS when the drawn text is wider than the label's box.
        shown_fitting(cx, &key);
        for (text, _) in shown_text::shown(&key) {
            let pending = STUB_GAPS.iter().any(|(prefix, _)| key.starts_with(prefix));
            if crate::ui::shown_text::is_stub(&text) && !pending {
                found.push(format!("STUB: label {key} drew {text:?}"));
            }
        }
        drawn.push(key);
    }
    (found, drawn)
}

/// `expect` is part of a name or label key the surface must draw, so a surface that failed to open can't pass.
fn assert_fits(cx: &mut VisualTestContext, surface: &str, expect: &str) {
    let (found, drawn) = escapes(cx);
    assert!(
        drawn.iter().any(|d| d.contains(expect)),
        "precondition: {surface} draws {expect:?}; drawn: {drawn:?}"
    );
    assert!(
        found.is_empty(),
        "{surface}: {} node(s) leave their container:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[gpui::test]
fn every_surface_fits_a_narrow_window_with_long_names(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let mut config = AccountsConfig::load(&f.accounts_path).expect("load");
    config.accounts[0].label = ACCOUNT.into();
    config.save(&f.accounts_path).expect("save");
    git(&f.project_dir, &["init", "-q", "-b", BRANCH]);
    let deep = f.project_dir.join(DEEP_FILE);
    std::fs::create_dir_all(deep.parent().expect("parent")).expect("folders");
    std::fs::write(&deep, "fn main() {}\n").expect("file");
    git(&f.project_dir, &["add", "-A"]);
    git(&f.project_dir, &["commit", "-q", "-m", "init"]);
    std::fs::write(&deep, "fn main() { println!(); }\n").expect("edit");

    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    ws.update_in(cx, |ws, window, cx| {
        ws.rename_thread(id, TITLE.into(), window, cx);
        for p in &mut ws.projects {
            p.name = PROJECT.into();
        }
        ws.store_error = Some(STORE_ERROR.into());
    });
    f.store
        .lock()
        .expect("lock")
        .set_thread_branch(id, BRANCH)
        .expect("branch");
    super::side_chat_account_cut_test::with_meter(&thread, cx);
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.run_until_parked();
    super::side_chat_account_cut_test::assert_meter_drew(thread.entity_id(), cx);
    assert!(
        thread.read_with(cx, |t, _| t
            .composer
            .footer
            .machine
            .as_ref()
            .is_some_and(|m| m.len() > 40)),
        "precondition: the footer shows the long test machine name"
    );

    assert_fits(cx, "sidebar + thread + composer", "row-branch:");

    // #187: a table reply naming the long file twice. Each link stays one word, so the table scrolls sideways in its
    // lane instead of crushing the cells, and the frame stays inside the window.
    thread.update(cx, |t, cx| {
        t.items.push(super::thread_model::Item::Text(format!(
            "| File | Renamed to |\n|---|---|\n| `{DEEP_FILE}:1` | `{DEEP_FILE}:2` |\n"
        )));
        t.lists.reset(t.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    assert_fits(cx, "a table reply", "row-branch:");
    let (table, content) = (
        cx.debug_bounds("own-table").expect("the table reply's frame"),
        cx.debug_bounds("own-table-content").expect("the table's cells"),
    );
    assert!(table.right() <= px(900.) + slack(), "WINDOW: the table is {table:?}");
    assert!(
        content.size.width > table.size.width,
        "CRUSHED: the long links fit the lane only by breaking: cells {content:?} in {table:?}"
    );

    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    if !ws.read_with(cx, |ws, cx| {
        ws.dock.read(cx).is_dock_open(DockPlacement::Right)
    }) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    // At 900 the panel floats as a sheet: past its slide-in (#180), which starts 32 px right of its place.
    cx.executor().advance_clock(crate::ui::motion::SHEET * 2);
    cx.run_until_parked();
    assert_fits(cx, "Changes panel", "file-stem:src/an-unusually-long-folder-name");
    // #201: a Changes tab under 640 px stacks its file list above the diff; the list's names fit there too.
    // The window widens so the 560 px panel docks beside the thread instead of past the window's edge.
    let wide = ws.read_with(cx, |ws, cx| ws.dock.read(cx).dock_size(DockPlacement::Right));
    cx.simulate_resize(size(px(1200.), px(700.)));
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| {
            dock.set_dock_size(DockPlacement::Right, px(560.), window, cx)
        })
    });
    for _ in 0..2 {
        cx.update(|window, cx| {
            window.refresh();
            window.simulate_next_frame(cx);
        });
        cx.run_until_parked();
    }
    let tab = cx.debug_bounds("changed-files-tree").expect("the Changes list");
    assert!(
        cx.debug_bounds("changes-stacked").is_some(),
        "NOT_STACKED: the Changes list at a 560 px tab is {tab:?}"
    );
    assert_fits(cx, "Changes panel, stacked", "file-stem:src/an-unusually-long-folder-name");
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| {
            dock.set_dock_size(DockPlacement::Right, wide.unwrap_or(px(320.)), window, cx)
        })
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.run_until_parked();

    cx.dispatch_action(OpenFileTree);
    cx.run_until_parked();
    let expand = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Expand all folders") && s.visible())
        .expect("the Files toolbar's Expand all")
        .bounds()
        .center();
    cx.simulate_click(expand, gpui::Modifiers::none());
    cx.run_until_parked();
    assert_fits(cx, "Files panel", "an-unusually-long-folder-name");

    ws.update(cx, |ws, cx| ws.set_details_open(true, cx));
    cx.run_until_parked();
    // The card's rows aren't observed nodes: check the card and its branch row (the longest name) by selector.
    let window = cx.update(|window, _| window.viewport_size().width);
    let card = cx.debug_bounds("thread-details-card").expect("the details card");
    let branch = cx.debug_bounds("details-branch").expect("the card's branch row");
    assert!(
        card.right() <= window + slack() && card.left() >= px(0.),
        "WINDOW: the details card is {card:?} in a {window:?} window"
    );
    assert!(
        !outside(branch, card),
        "PARENT: the card's branch row {branch:?} leaves the card {card:?}"
    );
    assert_fits(cx, "thread details card", "Status bar");

    // #174: two side chats beside Files and Changes. Tabs whose titles differ only at the end draw apart when cut.
    // At 900 the panel floats at its own width (#173) instead of being squeezed, so narrow it as a drag would.
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| {
            dock.set_dock_size(DockPlacement::Right, px(280.), window, cx)
        })
    });
    for n in 1..=2 {
        thread.update(cx, |_, cx| {
            cx.emit(super::thread::ThreadViewEvent::Side(super::side_chat::SideAsk::New(None)))
        });
        super::worktree_thread_test::wait_until(cx, "the side chat tab", |cx| {
            ws.read_with(cx, |ws, _| ws.side_chats.len() == n)
        });
    }
    // #188: a finished turn with tokens and cost in the narrow side chat: its turn line drops whole items, never
    // cuts one at the panel's edge.
    let side_view = ws
        .read_with(cx, |ws, cx| ws.side_chats.last().map(|s| s.read(cx).view.clone()))
        .expect("the side chat's view");
    side_view.update(cx, |v, cx| {
        use super::thread_model::Item;
        v.items = vec![
            Item::Prompt("go".into()),
            Item::Thinking {
                id: "think".into(),
                text: "hmm".into(),
            },
            Item::Text("done".into()),
            Item::Done {
                is_error: false,
                duration_ms: 5900,
                cost_usd: 0.0421,
                total_usd: 0.0421,
                usage: Some(skyelab_agent::Usage {
                    input: 65_300,
                    output: 486,
                }),
                at_ms: Some(1),
                error: None,
                copied: false,
            },
        ]
        .into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let line = cx.debug_bounds("turn-meta").expect("the side chat's turn line");
    assert!(line.right() <= px(900.) + slack(), "WINDOW: the turn line is {line:?}");
    for item in ["turn-meta-0", "turn-meta-1", "turn-meta-2"] {
        let b = cx.debug_bounds(item).unwrap_or_else(|| panic!("precondition: the turn line lays out {item}"));
        let on_line = b.top() >= line.top() && b.bottom() <= line.bottom() + slack();
        assert!(!on_line || b.right() <= line.right() + slack(), "CUT_ITEM: {item} is {b:?} in {line:?}");
    }

    // #178/#179: the full check, as every step above. A strip that scrolls (under its edge fade) holds tabs past its
    // edge on purpose, so only those are let through: never the active tab, which must lie inside the strip.
    let (found, drawn) = escapes(cx);
    let active = "Side chat 2";
    let strip = cx.debug_bounds("dock-tabs-strip-Right").expect("the right dock's tab strip");
    // The right strip's tabs, found by lying on its row: only these may sit past its edge, under the fade.
    let scrolled: Vec<String> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(gpui::Role::Tab) && s.label() != Some(active))
        .filter(|s| s.bounds().top() < strip.bottom() && s.bounds().bottom() > strip.top())
        .filter(|s| s.bounds().right() > strip.left() - px(400.) && s.bounds().left() < strip.right() + px(400.))
        .map(|s| format!("PARENT: Some(Tab) {:?} at", s.label()))
        .collect();
    let found: Vec<_> = found
        .into_iter()
        .filter(|f| !(f.contains("outside Some(TabList)") && scrolled.iter().any(|t| f.starts_with(t.as_str()))))
        .collect();
    assert!(
        found.is_empty(),
        "side chats: {} node(s) leave their container:\n{}",
        found.len(),
        found.join("\n")
    );
    let account = format!("Account: {ACCOUNT}");
    assert!(
        drawn.contains(&account),
        "ACCOUNT_HIDDEN: a visible composer footer must name the account (the side chat floats over its thread); drawn: {drawn:?}"
    );
    let side = ws
        .read_with(cx, |ws, cx| ws.side_chats.last().map(|s| s.read(cx).view.entity_id()))
        .expect("the side chat's view");
    for what in ["footer-account", "footer-item-3"] {
        let b = cx
            .debug_bounds(Box::leak(format!("{what}-{side}").into_boxed_str()))
            .unwrap_or_else(|| panic!("precondition: the side chat footer draws {what}"));
        assert!(b.right() <= px(900.5), "WINDOW: the side chat footer's {what} is {b:?}");
    }
    let tab = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(active) && s.role() == Some(gpui::Role::Tab))
        .expect("the active side chat tab");
    assert!(
        !outside(tab.bounds(), strip),
        "ACTIVE_HIDDEN: the active tab {:?} leaves its strip {strip:?}",
        tab.bounds()
    );

    let cut = |title: &str| {
        shown_text::shown(&format!("side-chat-tab {title}"))
            .into_iter()
            .next()
            .map(|(text, _)| text)
            .unwrap_or_else(|| panic!("NOT_DRAWN: the {title:?} tab drew no title"))
    };
    let (one, two) = (cut("Side chat"), cut("Side chat 2"));
    assert!(
        one.contains('…') || two.contains('…'),
        "precondition: the strip cuts a side chat tab ({one:?}, {two:?})"
    );
    assert_ne!(one, two, "SAME_CUT: both side chat tabs draw {one:?}");

    // A terminal on another machine (1.13): its tab's "On <machine>" pill, with a long machine name, stays in the tab.
    ws.update_in(cx, |ws, window, cx| {
        let (terminal, events, _feed, _inputs) =
            skyelab_terminal::Terminal::remote(80, 24, "/remote/app".into());
        let view = cx.new(|cx| skyelab_terminal::TerminalView::new(terminal, events, cx));
        let remote = super::terminals::RemotePane {
            env: gpui::WeakEntity::new_invalid(),
            target: skyelab_client::TerminalTarget {
                project_id: 1,
                thread_id: None,
                script_id: None,
            },
            machine: MACHINE.into(),
        };
        let pane = super::terminal_panel::Pane::new(view, None, cx).on(remote);
        let panel = cx.new(|cx| super::terminal_panel::TerminalPanel::new(pane, None, None, cx));
        ws.add_terminal_panel(panel, window, cx);
    });
    assert_fits(cx, "a remote terminal tab", "terminal-machine");
}

