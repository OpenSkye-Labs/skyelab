//! The focus-model ratchet (docs/gpui/keyboard.md, "Focus model"): Tab and Shift-Tab walk the main surfaces, and every
//! stop must be a named kit control drawn inside the window, never nothing. Per-issue fixes (#185, #190, #206, #208,
//! #209, #210) each fixed one screen; this walks them all, so the next screen can't repeat them. A new surface goes
//! in here.

use super::focus_rig::{four_turns, rig_with_threads, stop, stop_problem};
use super::layout::ToggleRightPanel;
use crate::ui::dock::DockPlacement;
use gpui::{TestAppContext, VisualTestContext, px, size};

/// Problems that wait on a filed issue: (part of the problem text, issue). Remove the entry with the fix; an entry
/// that no longer matches fails the test, so the list can't go stale.
const KNOWN: &[(&str, u32)] = &[];

/// Presses `key` until a stop repeats (one cycle, at most 400 stops), checking each stop. The stop it started on must
/// be in the cycle: a stop Tab can leave but never come back to is a trap of its own.
fn walk(cx: &mut VisualTestContext, surface: &str, key: &str, found: &mut Vec<String>, used: &mut Vec<&str>) -> Vec<String> {
    let label = |s: &Option<crate::ui::test_support::FocusedStop>| match s {
        Some(s) => format!("{:?} {}", s.role, s.name),
        None => "-".into(),
    };
    let first = stop(cx);
    let at = |s: &Option<crate::ui::test_support::FocusedStop>| s.as_ref().map(|s| (s.name.clone(), s.bounds));
    let mut seen = Vec::new();
    let mut names = Vec::new();
    for _ in 0..400 {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        if let Some(p) = stop_problem(cx) {
            match KNOWN.iter().find(|(part, _)| p.contains(part)) {
                Some((part, _)) => used.push(part),
                None => found.push(format!("{surface}, {key} after {:?}: {p}", names.last())),
            }
        }
        let now = stop(cx);
        if now.is_some() && seen.contains(&at(&now)) {
            if first.is_some() && !seen.contains(&at(&first)) {
                found.push(format!("{surface}: {key} never came back to {:?}; cycle: {names:?}", label(&first)));
            }
            return names;
        }
        seen.push(at(&now));
        names.push(label(&now));
    }
    names.truncate(60);
    found.push(format!("{surface}: {key} found no cycle in 400 stops: {names:?}"));
    names
}

#[gpui::test]
fn every_tab_stop_is_a_named_visible_control(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(40, cx);
    let _view = four_turns(&r, cx);
    let (mut found, mut used) = (Vec::new(), Vec::new());

    let forward = walk(cx, "sidebar + thread", "tab", &mut found, &mut used);
    let back = walk(cx, "sidebar + thread", "shift-tab", &mut found, &mut used);
    for (dir, names) in [("Tab", &forward), ("Shift-Tab", &back)] {
        let rows = names.iter().filter(|n| n.contains("Thread number")).count();
        if rows > 1 {
            found.push(format!("{dir}: the thread list is {rows} stops, not one roving stop"));
        }
    }
    for want in ["Thread number", "Fork from turn 1", "Worked for", "Search threads"] {
        for (dir, names) in [("Tab", &forward), ("Shift-Tab", &back)] {
            if !names.iter().any(|n| n.contains(want)) {
                found.push(format!("{dir} never reached {want:?}"));
            }
        }
    }

    // The tools panel floats as a sheet at 900 px, on its empty "Open a surface" tab (#206).
    cx.simulate_resize(size(px(900.), px(800.)));
    cx.run_until_parked();
    if !r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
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
