//! #168: every node whose right-click opens a menu offers AXShowMenu (an accessibility id starting with
//! `ui::MENU_ID_PREFIX`), and the right press AXShowMenu sends at the node's centre opens that node's menu: a reply, a
//! prompt, terminal tabs and the tools panel's tabs. A tab that opens no menu offers none, and one still offering it
//! once its dock is closed opens it.

use super::layout::ToggleRightPanel;
use super::surfaces::OpenThreadChanges;
use super::threads_test::{fixture as thread_fixture, open_workspace, project_thread, setup, type_and_send, wait_done};
use super::worktree_thread_test::{fixture, open_thread_with, wait_until};
use super::*;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, accesskit::Role};

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
    });
}

/// What AXShowMenu sends (`skyelab_ax_sys`): a right press and release at the node's centre.
fn show_menu(node: &ElementSnapshot, cx: &mut VisualTestContext) {
    let at = node.bounds().center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    draw(cx);
}

fn offers_menu(node: &ElementSnapshot) -> bool {
    node.accessibility_id()
        .is_some_and(|id| id.starts_with(crate::ui::MENU_ID_PREFIX))
}

fn node(cx: &mut VisualTestContext, role: Role, name_starts: &str) -> ElementSnapshot {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.role() == Some(role) && s.label().is_some_and(|l| l.starts_with(name_starts)))
        .unwrap_or_else(|| panic!("a {role:?} node named {name_starts}…"))
}

fn tabs(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(Role::Tab) && !s.hidden())
        .collect()
}

#[gpui::test]
fn a_reply_and_a_prompt_open_their_menu_from_assistive_tech(cx: &mut TestAppContext) {
    setup(cx);
    let f = thread_fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    draw(cx);
    for (role, name) in [(Role::Document, "Reply: "), (Role::Label, "Prompt: ")] {
        let n = node(cx, role, name);
        assert!(offers_menu(&n), "{name}… has no menu id: {:?}", n.accessibility_id());
        show_menu(&n, cx);
        assert!(
            thread.read_with(cx, |t, _| t.timeline.menu.is_open()),
            "AXShowMenu on {name}… opened no menu"
        );
        assert!(
            cx.debug_bounds("timeline-context-menu").is_some(),
            "{name}…: the menu isn't drawn"
        );
        cx.simulate_keystrokes("escape");
        draw(cx);
    }
}

#[gpui::test]
fn terminal_and_tools_panel_tabs_open_their_menu_from_assistive_tech(cx: &mut TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    for n in 1..=2 {
        cx.dispatch_action(NewTerminal);
        wait_until(cx, "a terminal", |cx| ws.read_with(cx, |ws, _| ws.terminals.len() == n));
    }
    cx.dispatch_action(OpenThreadChanges);
    cx.dispatch_action(OpenDevices);
    draw(cx);
    let offered: Vec<_> = tabs(cx).into_iter().filter(offers_menu).collect();
    // Two terminals, and the tools panel's Surfaces, Changes and Devices.
    assert!(offered.len() >= 5, "tabs with a menu id: {:?}", offered.iter().map(|t| t.label()).collect::<Vec<_>>());
    for tab in offered {
        show_menu(&tab, cx);
        assert!(
            ws.read_with(cx, |ws, _| ws.tab_menu.is_open()),
            "AXShowMenu on the {:?} tab opened no menu",
            tab.label()
        );
        cx.simulate_keystrokes("escape");
        draw(cx);
    }
    // Tabs elsewhere (none, or another group's) offer no menu the app doesn't open.
    for tab in tabs(cx).into_iter().filter(|t| !offers_menu(t)) {
        show_menu(&tab, cx);
        assert!(
            !ws.read_with(cx, |ws, _| ws.tab_menu.is_open()),
            "the {:?} tab opens a menu but offers no AXShowMenu",
            tab.label()
        );
    }

    // Collapsed groups: any tab still offering the menu must still open it.
    cx.dispatch_action(ToggleBottomPanel);
    cx.dispatch_action(ToggleRightPanel);
    draw(cx);
    for tab in tabs(cx).into_iter().filter(offers_menu) {
        show_menu(&tab, cx);
        assert!(
            ws.read_with(cx, |ws, _| ws.tab_menu.is_open()),
            "a collapsed group's {:?} tab offers AXShowMenu with no menu behind it",
            tab.label()
        );
        cx.simulate_keystrokes("escape");
        draw(cx);
    }
}
