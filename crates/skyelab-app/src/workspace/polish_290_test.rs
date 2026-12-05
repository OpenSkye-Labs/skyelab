//! #290: Usage, Scheduled tasks and side panel polish: a reset bar's age says "ago", a signed-out account's
//! Usage card says only "Not signed in", the new-thread draft says how to get a side chat, Commit waits for a
//! message and Add for a name and a command.

use super::changes_clean_tree_test::drawn_id;
use super::details_panel::{AccountUsage, usage_age};
use super::focus_rig::rig_with_threads;
use super::git_menu_signin_test::node_id;
use super::layout::ToggleRightPanel;
use super::publish_test::thread_and_changes;
use super::usage_page_render::shows_no_reading;
use super::worktree_thread_test::wait_until;
use crate::ui::dock::DockPlacement;
use crate::ui::shown_text;
use gpui::{TestAppContext, px, size};

#[test]
fn a_reset_window_says_how_old_its_reading_is_in_words() {
    let now = 1_800_000_000_000;
    let at = now - 22 * 3_600_000;
    assert_eq!(usage_age(true, now, at), "22h ago", "AGE_READS_AS_RESET_IN: reset · 22h");
    assert_eq!(usage_age(false, now, at), "22h", "a live bar keeps its short age");
}

#[test]
fn a_signed_out_account_has_no_second_empty_note() {
    let mut a = AccountUsage {
        id: "out".into(),
        label: "Out".into(),
        provider: skyelab_core::Provider::Claude,
        windows: Vec::new(),
        limited: None,
        limited_ms: None,
        refresh_error: None,
    };
    for compact in [false, true] {
        assert!(shows_no_reading(&a, false, compact), "an empty signed-in account says so");
        assert!(!shows_no_reading(&a, true, compact), "DOUBLE_NOTE: Not signed in already says it");
    }
    a.refresh_error = Some("the usage poll failed".into());
    assert!(!shows_no_reading(&a, false, false), "the error says it");
}

#[gpui::test]
fn a_new_thread_draft_says_how_to_get_a_side_chat(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    cx.dispatch_action(super::NewThread);
    cx.run_until_parked();
    shown_text::clear();
    if !r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
    }
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let why = shown_text::shown("surface-why:Side chat").into_iter().next().map(|(t, _)| t);
    assert_eq!(why.as_deref(), Some("Send a first message to start a side chat."));
}

#[gpui::test]
fn commit_waits_for_a_message(cx: &mut TestAppContext) {
    let f = super::worktree_thread_test::fixture();
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    std::fs::write(f.project.join("new.txt"), "hi\n").expect("write");
    changes.update(cx, |c, cx| c.refresh(cx));
    wait_until(cx, "new.txt ticked", |cx| {
        changes.read_with(cx, |c, _| !c.selected.is_empty())
    });
    cx.run_until_parked();
    assert_eq!(node_id(cx, "commit").disabled(), Some(true), "COMMIT_ON_EMPTY_MESSAGE");
    let field = super::git_menu_signin_test::node(cx, "Commit message").bounds().center();
    cx.simulate_click(field, gpui::Modifiers::none());
    cx.simulate_input("Add new.txt");
    cx.run_until_parked();
    assert_eq!(node_id(cx, "commit").disabled(), None, "a message turns Commit on");
    assert!(drawn_id(cx, "commit").is_some());
}

#[gpui::test]
fn add_script_waits_for_a_name_and_a_command(cx: &mut TestAppContext) {
    use super::threads_test::{fixture, open_workspace, project_thread, setup};
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.dispatch_action(super::layout::ToggleThreadDetails);
    cx.run_until_parked();
    thread.update(cx, |t, cx| t.scripts.update(cx, |m, cx| m.set_open(true, cx)));
    cx.run_until_parked();
    assert_eq!(node_id(cx, "add-script").disabled(), Some(true), "ADD_ON_EMPTY_FORM");
    let name = cx.debug_bounds("script-name").expect("name field");
    cx.simulate_click(name.center(), gpui::Modifiers::none());
    cx.simulate_input("Tests");
    cx.run_until_parked();
    assert_eq!(node_id(cx, "add-script").disabled(), Some(true), "a name alone is not a script");
    let command = cx.debug_bounds("script-command").expect("command field");
    cx.simulate_click(command.center(), gpui::Modifiers::none());
    cx.simulate_input("npm test");
    cx.run_until_parked();
    assert_eq!(node_id(cx, "add-script").disabled(), None, "both filled turns Add on");
}

/// Review finding: a commit clears the message with set_value (no Change event); typing again must turn Commit back on.
#[gpui::test]
fn commit_turns_on_again_after_the_message_was_cleared(cx: &mut TestAppContext) {
    let f = super::worktree_thread_test::fixture();
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    std::fs::write(f.project.join("new.txt"), "hi\n").expect("write");
    changes.update(cx, |c, cx| c.refresh(cx));
    wait_until(cx, "new.txt ticked", |cx| {
        changes.read_with(cx, |c, _| !c.selected.is_empty())
    });
    cx.run_until_parked();
    let type_in = |cx: &mut gpui::VisualTestContext, text: &str| {
        let field = super::git_menu_signin_test::node(cx, "Commit message").bounds().center();
        cx.simulate_click(field, gpui::Modifiers::none());
        cx.simulate_input(text);
        cx.run_until_parked();
    };
    type_in(cx, "first");
    assert_eq!(node_id(cx, "commit").disabled(), None, "typed: Commit on");
    // What a finished commit does: clear the field with set_value, then redraw.
    changes.update_in(cx, |c, window, cx| {
        c.commit_message.update(cx, |m, cx| m.set_value("", window, cx));
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(node_id(cx, "commit").disabled(), Some(true), "cleared: Commit off");
    type_in(cx, "second");
    assert_eq!(node_id(cx, "commit").disabled(), None, "STALE_WAS_EMPTY: typing again must turn Commit on");
}
