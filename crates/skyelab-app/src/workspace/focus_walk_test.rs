//! The focus-model ratchet (docs/gpui/keyboard.md, "Focus model"): Tab and Shift-Tab walk the main surfaces, and every
//! stop must be a named kit control drawn inside the window, never nothing. Per-issue fixes (#185, #190, #206, #208,
//! #209, #210) each fixed one screen; this walks them all, so the next screen can't repeat them. A new surface goes
//! in here. Launch is a surface too: a layout restored with the tools sheet floating must start with the keys in the
//! sheet (`launch_sheet_focus_test`, #230), and no key ever reaches a page under a modal (`modal_key_guard_test`).

use super::focus_areas::Area;
use super::focus_rig::{four_turns, rig_with_threads, stop, stop_problem};
use super::layout::ToggleRightPanel;
use crate::ui::dock::DockPlacement;
use gpui::{TestAppContext, VisualTestContext, px};

/// Problems that wait on a filed issue: (part of the problem text, issue). Remove the entry with the fix; an entry
/// that no longer matches fails the test, so the list can't go stale.
const KNOWN: &[(&str, u32)] = &[];

/// The focus is on a named, visible tab of the dock's strip (a sheet's "Side chat"): a kit control with its own name
/// and ring that doesn't report itself as a tracked stop.
fn on_dock_tab(cx: &mut VisualTestContext) -> bool {
    let window = cx.update(|window, _| gpui::Bounds::new(gpui::point(px(0.), px(0.)), window.viewport_size()));
    cx.update(|window, _| crate::ui::test_support::focused_node(window)).is_some_and(|n| {
        n.role() == Some(gpui::accesskit::Role::Tab)
            && n.label().is_some_and(|l| !l.trim().is_empty())
            && n.visible()
            && window.contains(&n.bounds().center())
    })
}

/// Presses `key` until a stop repeats (one cycle, at most 400 stops), checking each stop. The stop it started on must
/// be in the cycle when it is a Tab stop: one Tab can leave but never come back to is a trap of its own.
pub(crate) fn walk(cx: &mut VisualTestContext, surface: &str, key: &str, found: &mut Vec<String>, used: &mut Vec<&str>) -> Vec<String> {
    let label = |s: &Option<crate::ui::test_support::FocusedStop>| match s {
        Some(s) => format!("{:?} {}", s.role, s.name),
        None => "-".into(),
    };
    let first = stop(cx);
    // A stop is its focus handle: after a scroll another control can sit where an earlier one was drawn.
    let at = |_: &Option<crate::ui::test_support::FocusedStop>, cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.focused(cx))
    };
    let first_at = at(&first, cx);
    // Where the keys rest without being a Tab stop (a panel's named root, #185) needn't come round again.
    let first_is_stop = first_at.as_ref().is_some_and(|f| f.tab_stop);
    let mut seen = Vec::new();
    let mut names = Vec::new();
    for _ in 0..400 {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        // Only the "not a kit control" problem is the dock tab's: no stop means `stop_problem` checked nothing else.
        if let Some(p) = stop_problem(cx).filter(|_| stop(cx).is_some() || !on_dock_tab(cx)) {
            match KNOWN.iter().find(|(part, _)| p.contains(part)) {
                Some((part, _)) => used.push(part),
                None => found.push(format!("{surface}, {key} after {:?}: {p}", names.last())),
            }
        }
        let now = stop(cx);
        let now_at = at(&now, cx);
        if now.is_some() && seen.contains(&now_at) {
            if first.is_some() && first_is_stop && !seen.contains(&first_at) {
                found.push(format!("{surface}: {key} never came back to {:?}; cycle: {names:?}", label(&first)));
            }
            return names;
        }
        seen.push(now_at);
        names.push(label(&now));
    }
    names.truncate(60);
    found.push(format!("{surface}: {key} found no cycle in 400 stops: {names:?}"));
    names
}

#[gpui::test]
fn every_tab_stop_is_a_named_visible_control(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(40, cx);
    let view = four_turns(&r, cx);
    let (mut found, mut used) = (Vec::new(), Vec::new());

    let forward = walk(cx, "sidebar + thread", "tab", &mut found, &mut used);
    let back = walk(cx, "sidebar + thread", "shift-tab", &mut found, &mut used);
    for (dir, names) in [("Tab", &forward), ("Shift-Tab", &back)] {
        // A sidebar row's name carries its project, "demo".
        let rows = names.iter().filter(|n| n.contains(", demo, ")).count();
        if rows > 1 {
            found.push(format!("{dir}: the thread list is {rows} stops, not one roving stop"));
        }
    }
    // The list's one stop is the shown thread's row (#208).
    for want in ["Four turns, demo", "Fork from turn 1", "Worked for", "Search threads", "Terminal", "Devices", "Folder: "] {
        for (dir, names) in [("Tab", &forward), ("Shift-Tab", &back)] {
            if !names.iter().any(|n| n.contains(want)) {
                found.push(format!("{dir} never reached {want:?}"));
            }
        }
    }

    // The same thread scrolled to its top, its Scroll to end pill showing (#220): Shift-Tab from the composer starts at
    // the last turn, below the view, and the walk still reaches every turn.
    let top = || gpui::ListOffset { item_ix: 0, offset_in_item: gpui::px(0.) };
    view.read_with(cx, |v, _| v.own_list().scroll_to(top()));
    cx.executor().advance_clock(super::timeline_list::SCROLL_TO_END_AFTER * 2);
    view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    match stop(cx) {
        Some(s) if s.name.contains("Fork from turn 4") => {}
        s => found.push(format!("scrolled up: Shift-Tab from the composer went to {:?}", s.map(|s| s.name))),
    }
    view.read_with(cx, |v, _| v.own_list().scroll_to(top()));
    cx.executor().advance_clock(super::timeline_list::SCROLL_TO_END_AFTER * 2);
    view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    let back = walk(cx, "thread scrolled up", "shift-tab", &mut found, &mut used);
    for turn in 1..=4 {
        if !back.iter().any(|n| n.contains(&format!("Fork from turn {turn}"))) {
            found.push(format!("scrolled up: Shift-Tab never reached turn {turn}"));
        }
    }

    // The tools panel floats as a sheet at 900 px, on its empty "Open a surface" tab (#206).
    super::focus_rig::resize(&r, 900., 800., cx);
    if !r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    super::focus_rig::settle_sheet(cx);
    walk(cx, "Open a surface sheet", "tab", &mut found, &mut used);
    walk(cx, "Open a surface sheet", "shift-tab", &mut found, &mut used);

    // A dialog closed with Esc gives the focus back to a named control.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::OpenSettings);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    if let Some(p) = stop_problem(cx) {
        found.push(format!("after Esc closed Settings: {p}"));
    }

    let owned: Vec<_> = KNOWN.iter().filter(|(_, n)| [208, 209, 210, 206, 185, 194].contains(n)).collect();
    assert!(owned.is_empty(), "KNOWN may not park the issues this ratchet fixed: {owned:?}");
    let stale: Vec<_> = KNOWN.iter().filter(|(part, _)| !used.contains(part)).collect();
    assert!(stale.is_empty(), "KNOWN entries no longer seen: {stale:?}");
    assert!(found.is_empty(), "focus problems:\n{}", found.join("\n"));
}

/// #235: Devices opened from the status bar puts the keys on its named group, and Tab walks it onto named stops.
#[gpui::test]
fn devices_opened_from_the_status_bar_walks_onto_named_stops(cx: &mut TestAppContext) {
    let (_r, cx) = rig_with_threads(1, cx);
    super::focus_rig::press_until(cx, "tab", |n| n == "Devices");
    super::focus_rig::press(cx, "enter");
    let (mut found, mut used) = (Vec::new(), Vec::new());
    match stop(cx) {
        Some(s) if s.name == "Devices" => {}
        s => found.push(format!("opening Devices put the keys on {:?}", s.map(|s| s.name))),
    }
    for key in ["tab", "shift-tab"] {
        let names = walk(cx, "Devices", key, &mut found, &mut used);
        if !names.iter().any(|n| n.contains("Refresh")) {
            found.push(format!("{key} never reached the panel's Refresh: {names:?}"));
        }
    }
    assert!(found.is_empty(), "focus problems:\n{}", found.join("\n"));
}

/// The Changes panel (#231): its file tree and its diff are one roving stop each, and every stop is a named control.
#[gpui::test]
fn the_changes_panel_walks_onto_named_stops(cx: &mut TestAppContext) {
    let (_view, cx) = super::changes_keys_test::changes_open(cx);
    let (mut found, mut used) = (Vec::new(), Vec::new());
    for key in ["tab", "shift-tab"] {
        let names = walk(cx, "Changes", key, &mut found, &mut used);
        let tree = names.iter().filter(|n| n.starts_with("TreeItem ")).count();
        let rows = names.iter().filter(|n| n.contains("Comment on ")).count();
        if tree != 1 || rows != 1 {
            found.push(format!("{key}: {tree} file-tree stops and {rows} diff stops, want one each: {names:?}"));
        }
    }
    assert!(found.is_empty(), "focus problems:\n{}", found.join("\n"));
}

/// What's wrong with an F6 landing, if anything: a named kit control passes, and so does the area's own root when it
/// is a named region with a role (the sidebar's "Sidebar", a conversation's "Conversation"), which a screen reader
/// announces as it lands (#218). `on_root`: the focus is that root itself, not something unnamed inside it.
fn landing_problem(on_root: bool, cx: &mut VisualTestContext) -> Option<String> {
    let problem = stop_problem(cx)?;
    let region = cx.update(|window, _| crate::ui::test_support::focused_node(window)).filter(|s| {
        s.label().is_some_and(|l| !l.trim().is_empty())
            && !matches!(s.role(), None | Some(gpui::accesskit::Role::Unknown | gpui::accesskit::Role::GenericContainer))
    });
    (!on_root || region.is_none()).then_some(problem)
}

/// F6 and Shift-F6 round the areas, checking each landing is a named kit control or a named region, so a screen
/// reader announces where it went.
/// One F6 and one Shift-F6 round; returns the areas the keys reached.
fn f6_round(ws: &gpui::Entity<super::Workspace>, cx: &mut VisualTestContext, surface: &str, found: &mut Vec<String>) -> Vec<Area> {
    let mut all = Vec::new();
    for key in ["f6", "shift-f6"] {
        let mut reached = Vec::new();
        for i in 0..6 {
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            let (area, on_root) = ws.update_in(cx, |ws, window, cx| {
                match ws.areas(window, cx).into_iter().find(|(.., inside)| *inside) {
                    Some((a, root, _)) => (Some(a), root.is_focused(window)),
                    None => (None, false),
                }
            });
            reached.extend(area);
            if let Some(p) = landing_problem(on_root, cx) {
                found.push(format!("{surface}, {key} #{} into {area:?}: {p}", i + 1));
            }
        }
        // A round that never leaves one area must not pass.
        if !reached.contains(&Area::Composer) {
            found.push(format!("{surface}: {key} never reached the composer: {reached:?}"));
        }
        all.extend(reached);
    }
    all
}

/// #214: on the empty new-thread page the conversation has no control, so F6 into it left the focus on the window.
#[gpui::test]
fn every_f6_area_of_the_empty_new_thread_page_lands_on_a_named_control(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(3, cx);
    let mut found = Vec::new();
    cx.dispatch_action(crate::workspace::NewThread);
    cx.run_until_parked();
    f6_round(&r.ws, cx, "empty new thread", &mut found);
    assert!(found.is_empty(), "F6 landings:\n{}", found.join("\n"));
}

/// #218: F6 into the conversation of a thread with messages, and into the tools panel showing its side chat, focused
/// the thread's root, which had no name: assistive tech reported the window.
#[gpui::test]
fn every_f6_area_of_a_thread_with_messages_lands_on_a_named_control(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(3, cx);
    let _view = four_turns(&r, cx);
    let mut found = Vec::new();
    f6_round(&r.ws, cx, "thread with turns", &mut found);
    assert!(found.is_empty(), "F6 landings:\n{}", found.join("\n"));
}

#[cfg(unix)] // the side chat's agent is the fake shell script
#[gpui::test]
fn every_f6_area_with_a_side_chat_open_lands_on_a_named_control(cx: &mut TestAppContext) {
    let f = super::worktree_thread_test::fixture();
    let (ws, thread, cx) = super::worktree_thread_test::open_thread_with(&f, true, cx);
    cx.update(|window, _| window.activate_window());
    super::side_chat::follow_test::with_side_chat(&ws, &thread, cx);
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    let mut found = Vec::new();
    if !f6_round(&ws, cx, "side chat open", &mut found).contains(&Area::Right) {
        found.push("side chat open: F6 never reached the side chat".into());
    }
    assert!(found.is_empty(), "F6 landings:\n{}", found.join("\n"));
}

/// The side chat narrowed into a sheet while its prompt has the keys (#222): Tab stays on named stops inside it, and
/// Esc out of the prompt lands on a named stop, not the window.
#[cfg(unix)] // the side chat's agent is the fake shell script
#[gpui::test]
fn a_side_chat_narrowed_into_a_sheet_walks_and_closes_onto_named_stops(cx: &mut TestAppContext) {
    let f = super::worktree_thread_test::fixture();
    let (ws, thread, cx) = super::worktree_thread_test::open_thread_with(&f, true, cx);
    cx.update(|window, _| window.activate_window());
    super::side_chat::follow_test::with_side_chat(&ws, &thread, cx);
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    let (mut found, mut used) = (Vec::new(), Vec::new());
    let inline = walk(cx, "side chat beside the page", "tab", &mut found, &mut used);
    if !inline.iter().any(|n| n.contains("More actions: Side chat")) {
        found.push(format!("beside the page, Tab never reached the panel's menu: {inline:?}"));
    }
    side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(800.)));
    ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
    super::focus_rig::settle_sheet(cx);
    assert!(ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "precondition: the panel floats");
    let sheet = walk(cx, "side chat sheet", "tab", &mut found, &mut used);
    if !sheet.iter().any(|n| n.contains("More actions: Side chat")) {
        found.push(format!("in the sheet, Tab never reached the panel's menu: {sheet:?}"));
    }
    for _ in 0..sheet.len() {
        if stop(cx).is_some_and(|s| s.name.contains("More actions")) {
            break;
        }
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let items: Vec<String> = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(gpui::accesskit::Role::MenuItem))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    for want in ["Maximize Panel", "Close tools panel"] {
        if !items.iter().any(|n| n == want) {
            found.push(format!("Enter on the panel's menu button opened no {want:?}: {items:?}"));
        }
    }
    // Its last item, the sheet's own close (else only the backdrop, outside the trap, and Esc), works from the keys.
    cx.simulate_keystrokes("up enter");
    cx.run_until_parked();
    if ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()) {
        found.push("Close tools panel, picked from the keyboard, left the sheet open".into());
    }
    if let Some(p) = stop_problem(cx) {
        found.push(format!("after the menu closed the side chat sheet: {p}"));
    }
    // Opened again, Esc closes it too.
    ws.update_in(cx, |ws, window, cx| ws.toggle(DockPlacement::Right, window, cx));
    super::focus_rig::settle_sheet(cx);
    assert!(ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "precondition: the sheet opened again");
    side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    if let Some(p) = stop_problem(cx) {
        found.push(format!("after Esc closed the side chat sheet: {p}"));
    }
    assert!(found.is_empty(), "focus problems:\n{}", found.join("\n"));
}

