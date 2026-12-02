//! The keys never go dead, and a hidden region gives them back to a named control (#225, #226; docs/gpui/keyboard.md,
//! Focus model rule 4). #225: after a side chat reply, Esc closed the 900 pt sheet onto a handle that wasn't drawn;
//! GPUI then sent every key from the window's root, above every key context, so Tab, F6, ⌘K and ⌘B all did nothing
//! until a click. #226: Esc on the inline tools panel's F6 stop hid it onto the workspace root, which has no name.

use super::focus_rig::{four_turns, rig_with_threads, stop, stop_problem};
use super::layout::ToggleRightPanel;
use super::thread::ThreadView;
use crate::palette::OPEN_PALETTE_KEY;
use crate::ui::dock::DockPlacement;
use gpui::{Entity, FocusHandle, TestAppContext, VisualTestContext};

/// Puts the focus on a handle nothing draws, the state #225's close left behind. Focusing it from a drawn focus fires
/// GPUI's focus-lost, which lands it; one that missed that event stays dead. Here it is missed while the window is in
/// the background (`land_focus` leaves a background window's focus alone), then the window comes back.
fn kill_focus(cx: &mut VisualTestContext) -> FocusHandle {
    cx.deactivate_window();
    cx.run_until_parked();
    let ghost = cx.update(|window, cx| {
        let ghost = cx.focus_handle();
        ghost.focus(window, cx);
        ghost
    });
    cx.run_until_parked();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert!(
        !cx.update(|window, cx| crate::ui::focus_is_live(window, cx)),
        "precondition: the focus is on a handle that isn't drawn"
    );
    ghost
}

fn prompt_focused(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> bool {
    view.update_in(cx, |v, window, cx| {
        gpui::Focusable::focus_handle(v.prompt.read(cx), cx).is_focused(window)
    })
}

/// ⌘K opens the palette, and Esc closes it again.
fn palette_opens(cx: &mut VisualTestContext) -> bool {
    cx.simulate_keystrokes(OPEN_PALETTE_KEY);
    cx.run_until_parked();
    let open = cx.update(crate::ui::has_active_dialog);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    open
}

#[gpui::test]
fn every_key_works_after_the_focus_lands_on_a_handle_that_isnt_drawn(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(3, cx);
    let view = four_turns(&r, cx);
    let mut found = Vec::new();

    let _ghost = kill_focus(cx);
    if !palette_opens(cx) {
        found.push("⌘K didn't open the palette".to_owned());
    }

    let _ghost = kill_focus(cx);
    let left = |cx: &mut VisualTestContext| r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Left));
    let before = left(cx);
    cx.simulate_keystrokes(super::keys::TOGGLE_SIDEBAR_KEY);
    cx.run_until_parked();
    if left(cx) == before {
        found.push("⌘B didn't toggle the sidebar".into());
    }
    cx.simulate_keystrokes(super::keys::TOGGLE_SIDEBAR_KEY);
    cx.run_until_parked();

    let _ghost = kill_focus(cx);
    cx.simulate_keystrokes("f6");
    cx.run_until_parked();
    // F6 moves on from where the focus landed (the prompt) to the next area, a named region or control (#218).
    let named = cx.update(|window, _| crate::ui::test_support::focused_node(window)).is_some_and(|n| {
        n.label().is_some_and(|l| !l.trim().is_empty())
    });
    if !cx.update(|window, cx| crate::ui::focus_is_live(window, cx)) || !named || prompt_focused(&view, cx) {
        found.push("F6 didn't move the focus to a named area".into());
    }

    // Tab starts the walk at the top of the window, as it does with nothing focused.
    let _ghost = kill_focus(cx);
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    match stop(cx) {
        Some(s) if s.name == "Home" => {}
        s => found.push(format!("Tab went to {:?}, not the rail's first stop", s.map(|s| s.name))),
    }

    // Esc, the key #225's reporter pressed first, lands on the thread's prompt.
    let _ghost = kill_focus(cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    if !prompt_focused(&view, cx) {
        found.push("Esc didn't land on the thread's prompt".into());
    }
    assert!(found.is_empty(), "dead keys:\n{}", found.join("\n"));
}

/// After a region holding the focus hid: the focus is on a named control (`on_prompt`: the thread's prompt), and ⌘K
/// still works. A new hideable region goes in the tests below.
fn hidden_lands_on_the_prompt(
    region: &str,
    on_prompt: bool,
    view: &Entity<ThreadView>,
    cx: &mut VisualTestContext,
    found: &mut Vec<String>,
) {
    if let Some(p) = stop_problem(cx) {
        found.push(format!("{region}: {p}"));
    }
    if on_prompt && !prompt_focused(view, cx) {
        found.push(format!("{region}: the focus isn't on the thread's prompt"));
    }
    if !palette_opens(cx) {
        found.push(format!("{region}: ⌘K didn't open the palette"));
    }
}

#[gpui::test]
fn hiding_a_region_with_the_focus_inside_lands_on_the_prompt(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(3, cx);
    let view = four_turns(&r, cx);
    let mut found = Vec::new();
    let right_open = |cx: &mut VisualTestContext| r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right));

    // #226: the inline tools panel on "Open a surface", F6 onto its stop, Esc.
    if !right_open(cx) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    r.ws.update_in(cx, |ws, window, cx| {
        let (panel, _) = ws.dock_focus(DockPlacement::Right, window, cx).expect("the tools panel shows a tab");
        panel.focus(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    if right_open(cx) {
        found.push("tools panel: Esc didn't hide it".into());
    }
    hidden_lands_on_the_prompt("tools panel", true, &view, cx, &mut found);

    // The details card with the keys inside it.
    cx.dispatch_action(super::layout::ToggleThreadDetails);
    cx.run_until_parked();
    r.ws.update_in(cx, |ws, window, cx| gpui::Focusable::focus_handle(ws.details.read(cx), cx).focus(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    hidden_lands_on_the_prompt("details card", true, &view, cx, &mut found);

    // Settings, closed with Esc.
    cx.dispatch_action(crate::workspace::OpenSettings);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    hidden_lands_on_the_prompt("Settings", true, &view, cx, &mut found);

    // A dialog (the palette) closed with Esc.
    cx.simulate_keystrokes(OPEN_PALETTE_KEY);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    hidden_lands_on_the_prompt("palette", true, &view, cx, &mut found);

    // The tools sheet at 900 pt, Esc on its tab.
    super::focus_rig::resize(&r, 900., 800., cx);
    if !right_open(cx) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    if right_open(cx) {
        found.push("tools sheet: Esc didn't close it".into());
    }
    hidden_lands_on_the_prompt("tools sheet", true, &view, cx, &mut found);

    assert!(found.is_empty(), "focus after a hide:\n{}", found.join("\n"));
}

/// #225 at the reporter's conditions: a side chat with a reply, in the 900 pt sheet, Esc from its prompt; and the
/// side chat inline, its tab closed with the keys inside.
#[cfg(unix)] // the side chat's agent is the fake shell script
#[gpui::test]
fn hiding_a_side_chat_with_the_focus_inside_lands_on_the_prompt(cx: &mut TestAppContext) {
    use super::worktree_thread_test::{fixture, open_thread_with, send, wait_until};
    let f = fixture();
    let (ws, thread, cx) = open_thread_with(&f, true, cx);
    cx.update(|window, _| window.activate_window());
    super::side_chat::follow_test::with_side_chat(&ws, &thread, cx);
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    let mut found = Vec::new();

    // Inline: the side chat's tab closed (⌘W) while its prompt has the keys.
    side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    cx.dispatch_action(super::layout::CloseTab);
    cx.run_until_parked();
    hidden_lands_on_the_prompt("side chat tab closed (its neighbour tab)", false, &thread, cx, &mut found);

    // In the sheet, after a reply: the reporter's steps.
    super::side_chat::follow_test::with_side_chat(&ws, &thread, cx);
    let side = ws.read_with(cx, |ws, cx| ws.side_chats.last().expect("a side chat").read(cx).view.clone());
    cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(800.)));
    ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
    cx.run_until_parked();
    if !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    send(cx);
    wait_until(cx, "the side chat's reply", |cx| side.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running()));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    hidden_lands_on_the_prompt("side chat sheet after a reply", true, &thread, cx, &mut found);
    assert!(found.is_empty(), "focus after a hide:\n{}", found.join("\n"));
}

/// A dead focus lands on the prompt, but Return, ⌘-Return, Space, typed text and ⌥-typed text aren't run again there.
/// In a thread whose Return sends (the fake agent's).
#[cfg(unix)] // the thread's agent is the fake shell script
#[gpui::test]
fn return_on_a_dead_focus_does_not_send_the_draft(cx: &mut TestAppContext) {
    let f = super::worktree_thread_test::fixture();
    let (_ws, view, cx) = super::worktree_thread_test::open_thread_with(&f, true, cx);
    cx.update(|window, _| window.activate_window());
    view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.run_until_parked();
    cx.simulate_input("keep this draft");
    cx.run_until_parked();
    let draft = |cx: &mut VisualTestContext| view.read_with(cx, |v, cx| v.prompt.read(cx).value().to_string());
    assert_eq!(draft(cx), "keep this draft", "precondition: the draft is typed");
    for key in ["enter", "secondary-enter", "space", "x", "secondary-backspace"] {
        let _ghost = kill_focus(cx);
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        assert!(prompt_focused(&view, cx), "{key}: the focus landed on the prompt");
        assert_eq!(draft(cx), "keep this draft", "{key}: the draft is unsent and untouched");
        assert!(view.read_with(cx, |v, _| v.thread.is_none()), "{key}: nothing was sent");
    }
    // ⌥A as macOS sends it: the key carries the "å" it types.
    let _ghost = kill_focus(cx);
    let alt_a = gpui::Keystroke {
        modifiers: gpui::Modifiers { alt: true, ..Default::default() },
        key: "a".into(),
        key_char: Some("å".into()),
    };
    cx.update(|window, cx| window.dispatch_keystroke(alt_a, cx));
    cx.run_until_parked();
    assert_eq!(draft(cx), "keep this draft", "⌥A: the draft is untouched");
    // Control: on a live focus the same Return sends, so the check above can fail.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(draft(cx), "", "control: a Return on the prompt sends the draft");
}

/// The landing's check runs before a frame draws, so it must leave a focus that moved on in the meantime: the
/// replayed ⌘K's palette field, focused before it was ever drawn.
#[gpui::test]
fn a_landing_check_leaves_a_focus_that_moved_on(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(3, cx);
    let view = four_turns(&r, cx);
    let ws = r.ws.clone();
    cx.update(|window, cx| {
        ws.update(cx, |ws, cx| ws.land_focus(window, cx));
        let key = gpui::Keystroke::parse(OPEN_PALETTE_KEY).expect("the palette key parses");
        window.dispatch_keystroke(key, cx);
        window.simulate_next_frame(cx);
        window.simulate_next_frame(cx);
    });
    cx.run_until_parked();
    assert!(cx.update(crate::ui::has_active_dialog), "precondition: the palette is open");
    assert!(!prompt_focused(&view, cx), "the focus went back to the prompt behind the open palette");
}
