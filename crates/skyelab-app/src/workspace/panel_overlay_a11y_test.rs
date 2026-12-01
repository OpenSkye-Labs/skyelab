//! Acceptance (#173): the floating tools panel is a modal sheet for the keyboard and for assistive tech. It takes the
//! keys when it shows and gives them back to where they were when Esc or its backdrop closes it, the thread under it
//! leaves the accessibility tree, and the backdrop is a named button.

use super::layout::ToggleRightPanel;
use super::worktree_thread_test::{Fixture, fixture, open_thread};
use super::{ThreadView, Workspace};
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::accesskit::Role;
use gpui::{Entity, Focusable as _, VisualTestContext, px, size};

/// A thread on a 760 px window in the default layout (sidebar open, #185) with its prompt focused, then the tools
/// panel opened: it floats.
fn floating<'a>(
    f: &Fixture,
    cx: &'a mut gpui::TestAppContext,
) -> (Entity<Workspace>, Entity<ThreadView>, &'a mut VisualTestContext) {
    let (ws, thread, cx) = open_thread(f, cx);
    cx.simulate_resize(size(px(760.), px(640.)));
    ws.update_in(cx, |ws, window, cx| {
        if !ws.dock.read(cx).is_dock_open(DockPlacement::Left) {
            ws.toggle(DockPlacement::Left, window, cx);
        }
        if ws.dock.read(cx).is_dock_open(DockPlacement::Right) {
            ws.toggle(DockPlacement::Right, window, cx);
        }
    });
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    cx.dispatch_action(ToggleRightPanel);
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "the panel floats");
    assert!(
        ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Left)),
        "SIDEBAR_CLOSED: opening the sheet left the sidebar as the user set it (#185)"
    );
    (ws, thread, cx)
}

fn prompt_focused(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> bool {
    thread.update_in(cx, |t, window, cx| t.prompt.read(cx).focus_handle(cx).is_focused(window))
}

fn keys_in_panel(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    ws.update_in(cx, |ws, window, cx| {
        ws.dock_focus(DockPlacement::Right, window, cx).is_some_and(|(_, inside)| inside)
    })
}

fn right_open(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right))
}

#[gpui::test]
fn escape_closes_the_sheet_and_gives_the_keys_back(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = floating(&f, cx);
    assert!(keys_in_panel(&ws, cx), "the sheet took the keys");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!right_open(&ws, cx), "Esc closed it");
    assert!(prompt_focused(&thread, cx), "the keys are back in the prompt");
}

#[gpui::test]
fn the_backdrop_is_a_button_that_closes_the_sheet(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = floating(&f, cx);
    let tree = cx.update(|window, _| snapshots(window));
    let backdrop = tree
        .iter()
        .find(|s| s.label() == Some("Close tools panel"))
        .expect("the backdrop is a node named Close tools panel");
    assert_eq!(backdrop.role(), Some(Role::Button));
    assert!(!backdrop.hidden());
    let prompt = tree
        .iter()
        .find(|s| s.label() == Some("Message prompt"))
        .expect("the prompt is in the tree");
    assert!(prompt.hidden(), "the thread under the sheet is out of the accessibility tree");

    // Its part left of the sheet.
    let at = backdrop.bounds().origin + gpui::point(px(10.), px(200.));
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(!right_open(&ws, cx), "the backdrop closed it");
    assert!(prompt_focused(&thread, cx), "the keys are back in the prompt");
    let prompt = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Message prompt"))
        .expect("the prompt is in the tree");
    assert!(!prompt.hidden(), "the thread is back in the accessibility tree");
}

#[gpui::test]
fn widening_back_inline_gives_the_keys_back(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = floating(&f, cx);
    assert!(keys_in_panel(&ws, cx), "the sheet took the keys");
    cx.simulate_resize(size(px(1940.), px(1290.)));
    ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
    cx.run_until_parked();
    assert!(right_open(&ws, cx), "still open, beside the thread");
    assert!(prompt_focused(&thread, cx), "the keys are back in the prompt");
}
