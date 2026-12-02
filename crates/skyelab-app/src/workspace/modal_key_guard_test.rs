//! The modal key guard (#230): while a modal layer is open (the tools sheet, Settings, a dialog), no key and no typed
//! text reaches an element under it. #230's caret sat in the prompt behind the sheet; any path that leaves the focus
//! under a modal (a launch, a late `focus_prompt`, a focus restored behind it) is caught here, whatever its cause.
//! A new modal layer goes in here.

use super::focus_rig::{four_turns, resize, rig_with_threads, settle_sheet, stop_problem};
use super::layout::ToggleRightPanel;
use super::thread::ThreadView;
use crate::palette::OPEN_PALETTE_KEY;
use crate::ui::test_support::{focused_node, snapshots};
use gpui::{EntityInputHandler as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

/// Puts the focus on the thread's prompt under the open modal, as #230's launch left it. Done with the window in the
/// background, so nothing that watches the focus (Settings closes on focus-out) reacts before the keys arrive.
fn focus_behind(view: &Entity<ThreadView>, cx: &mut VisualTestContext) {
    cx.deactivate_window();
    cx.run_until_parked();
    view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.run_until_parked();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

fn prompt_text(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| v.prompt.read(cx).value().to_string())
}

const DRAFT: &str = "hidden draft";

/// Each key is the first one pressed after the focus was left on the prompt under `layer`: typed text and Return
/// must leave its draft as it was (a Return there would send it), and the keys end on a named stop in the layer.
fn keys_stay_out(
    layer: &str,
    still_open: impl Fn(&mut VisualTestContext) -> bool,
    inside: impl Fn(&mut VisualTestContext) -> bool,
    view: &Entity<ThreadView>,
    cx: &mut VisualTestContext,
    found: &mut Vec<String>,
) {
    assert!(still_open(cx), "precondition: {layer} is open");
    for key in ["x", "enter", "backspace"] {
        view.update_in(cx, |v, window, cx| v.prompt.update(cx, |p, cx| p.set_value(DRAFT, window, cx)));
        focus_behind(view, cx);
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        let text = prompt_text(view, cx);
        if text != DRAFT {
            found.push(format!("{layer}: {key} reached the prompt under it: {text:?}"));
        }
        if view.update_in(cx, |v, window, cx| v.prompt.read(cx).focus_handle(cx).is_focused(window)) {
            found.push(format!("{layer}: after {key} the prompt under it still has the focus"));
        }
        if !still_open(cx) {
            found.push(format!("{layer}: {key} closed it"));
            return;
        }
        if let Some(p) = stop_problem(cx) {
            found.push(format!("{layer}: after {key}: {p}"));
        }
        if !inside(cx) {
            let at = cx.update(|window, _| focused_node(window)).map(|n| format!("{:?} {:?}", n.role(), n.label()));
            found.push(format!("{layer}: after {key} the focus isn't inside it but on {at:?}"));
        }
    }
    view.update_in(cx, |v, window, cx| v.prompt.update(cx, |p, cx| p.set_value("", window, cx)));
}

#[gpui::test]
fn no_key_reaches_the_page_under_a_modal_layer(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    let view = four_turns(&r, cx);
    let mut found = Vec::new();

    // The tools sheet, at #230's window.
    resize(&r, 900., 800., cx);
    cx.dispatch_action(ToggleRightPanel);
    cx.run_until_parked();
    settle_sheet(cx);
    let ws = r.ws.clone();
    let sheet = move |cx: &mut VisualTestContext| ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay());
    // Anywhere in the floating sheet: its tab strip and header count, not only a panel's own handle.
    let in_sheet = |cx: &mut VisualTestContext| {
        let sheet = cx.debug_bounds("dock-overlay");
        cx.update(|window, _| focused_node(window))
            .is_some_and(|n| sheet.is_some_and(|b| b.contains(&n.bounds().center())))
    };
    keys_stay_out("tools sheet", &sheet, in_sheet, &view, cx, &mut found);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    settle_sheet(cx);
    if sheet(cx) {
        found.push("tools sheet: Esc didn't close it once the guard took the keys".into());
    }

    // A menu opened inside the sheet keeps its keys: its last item, picked with Up and Return, closes the sheet. A
    // guard that read the menu as outside the sheet would take those keys back into the sheet.
    if !sheet(cx) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
        settle_sheet(cx);
    }
    assert!(sheet(cx), "precondition: the sheet is open for its menu");
    for _ in 0..40 {
        if super::focus_rig::stop(cx).is_some_and(|s| s.name.contains("More actions")) {
            break;
        }
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let menu = cx
        .update(|window, _| snapshots(window))
        .iter()
        .any(|s| s.role() == Some(gpui::accesskit::Role::MenuItem) && s.label() == Some("Close tools panel"));
    assert!(menu, "precondition: Return on the sheet's More actions opened its menu");
    cx.simulate_keystrokes("up enter");
    cx.run_until_parked();
    settle_sheet(cx);
    if sheet(cx) {
        found.push("sheet menu: Up and Return on Close tools panel left the sheet open".into());
    }

    // Settings.
    cx.dispatch_action(super::OpenSettings);
    cx.run_until_parked();
    let ws = r.ws.clone();
    let settings = move |cx: &mut VisualTestContext| ws.read_with(cx, |ws, _| ws.settings_open);
    let ws = r.ws.clone();
    let in_settings = move |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            ws.read(cx).settings.as_ref().is_some_and(|s| s.focus_handle(cx).contains_focused(window, cx))
        })
    };
    keys_stay_out("Settings", &settings, in_settings, &view, cx, &mut found);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // A dialog: the command palette.
    cx.simulate_keystrokes(OPEN_PALETTE_KEY);
    cx.run_until_parked();
    let dialog = |cx: &mut VisualTestContext| cx.update(crate::ui::has_active_dialog);
    let in_dialog = |cx: &mut VisualTestContext| {
        cx.update(|window, _| focused_node(window)).is_some_and(|n| format!("{:?}", n.path()).contains("\"dialog\""))
    };
    keys_stay_out("command palette", dialog, in_dialog, &view, cx, &mut found);

    assert!(found.is_empty(), "keys under a modal:\n{}", found.join("\n"));
}

/// The focused stop's text value (a field's text), for a text field that holds the keys.
fn focused_value(cx: &mut VisualTestContext) -> String {
    cx.update(|window, _| focused_node(window)).and_then(|n| n.value().map(str::to_owned)).unwrap_or_default()
}

const PASTE: &str = if cfg!(target_os = "macos") { "cmd-v" } else { "ctrl-v" };

/// The guard never takes keys meant for the modal: typing, paste and IME composition in a dialog's field (the palette's
/// search) and in Settings' search. A guard that misread its own layer's fields as
/// "outside" would land them and swallow the key.
#[gpui::test]
fn the_guard_leaves_keys_meant_for_the_modal_alone(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    let _view = four_turns(&r, cx);
    let mut found = Vec::new();
    let clip = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("pasted".into())))
    };

    // A dialog's text field: the command palette's search.
    cx.simulate_keystrokes(OPEN_PALETTE_KEY);
    cx.run_until_parked();
    assert!(cx.update(crate::ui::has_active_dialog), "precondition: the palette opened");
    cx.simulate_input("abc");
    clip(cx);
    cx.simulate_keystrokes(PASTE);
    cx.run_until_parked();
    let value = focused_value(cx);
    if !value.contains("abc") || !value.contains("pasted") {
        found.push(format!("palette search: typing and paste gave {value:?}"));
    }
    let field = cx.update(|_, cx| crate::palette::open_field(cx)).expect("precondition: the palette's field");
    field.update_in(cx, |i, window, cx| i.replace_and_mark_text_in_range(None, "ka", None, window, cx));
    cx.simulate_keystrokes("x");
    cx.run_until_parked();
    let after = field.read_with(cx, |i, _| i.value().to_string());
    if !after.contains('x') {
        found.push(format!("palette search: a key mid composition didn't reach the field: {after:?}"));
    }
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // Settings' search: typing, paste, and a key mid IME composition.
    cx.dispatch_action(super::OpenSettings);
    cx.run_until_parked();
    let search = r.ws.read_with(cx, |ws, cx| ws.settings.as_ref().map(|s| s.read(cx).search_input.clone()));
    let search = search.expect("precondition: Settings opened");
    search.update_in(cx, |i, window, cx| window.focus(&i.focus_handle(cx), cx));
    cx.run_until_parked();
    cx.simulate_input("abc");
    clip(cx);
    cx.simulate_keystrokes(PASTE);
    cx.run_until_parked();
    let value = search.read_with(cx, |i, _| i.value().to_string());
    if !value.contains("abc") || !value.contains("pasted") {
        found.push(format!("Settings search: typing and paste gave {value:?}"));
    }
    search.update_in(cx, |i, window, cx| i.replace_and_mark_text_in_range(None, "ka", None, window, cx));
    cx.simulate_keystrokes("x");
    cx.run_until_parked();
    let after = search.read_with(cx, |i, _| i.value().to_string());
    if !after.contains('x') {
        found.push(format!("Settings search: a key mid composition didn't reach the field: {after:?}"));
    }
    if !r.ws.read_with(cx, |ws, _| ws.settings_open) {
        found.push("Settings closed while typing in its own search".into());
    }
    assert!(found.is_empty(), "the guard took the modal's own keys:\n{}", found.join("\n"));
}

/// A menu the workspace draws for a control inside the sheet (the dock tab's right-click menu, drawn over the whole
/// window, outside the sheet's subtree) keeps its keys while the sheet is open: Down and Return pick Close tab.
#[gpui::test]
fn a_tab_menu_opened_from_the_sheet_keeps_its_keys(cx: &mut TestAppContext) {
    use super::surfaces::OpenThreadChanges;
    use gpui::{Modifiers, MouseButton};
    let f = super::worktree_thread_test::fixture();
    let (ws, _thread, cx) = super::worktree_thread_test::open_thread_with(&f, true, cx);
    cx.update(|window, _| window.activate_window());
    cx.dispatch_action(OpenThreadChanges);
    cx.run_until_parked();
    cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(800.)));
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
    settle_sheet(cx);
    assert!(ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "precondition: the panel floats");
    let tabs = |cx: &mut VisualTestContext| ws.read_with(cx, |ws, cx| ws.right_tab_count(cx));
    let before = tabs(cx);
    let at = cx.debug_bounds("dock-tab-1").expect("precondition: the Changes tab is drawn").center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.tab_menu.is_open()), "precondition: the tab's menu opened");
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(tabs(cx), before - 1, "Down and Return in the sheet tab's menu didn't pick Close tab");
}
