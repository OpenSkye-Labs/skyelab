//! Sign in on a needs-auth MCP row: a terminal runs the agent CLI's per-server login in the thread's folder, under
//! the thread's own account only, then the workspace offers to restart the agent so the server reconnects.

use super::github::mcp_login_args;
use super::thread::ThreadViewEvent;
use super::worktree_thread_test::{fixture, open_thread, open_thread_with, send, wait_until};
use crate::test_wait::wait_ticking;
use gpui::{Entity, VisualTestContext};

#[test]
fn mcp_login_args_name_the_server_after_dashdash() {
    // `--` keeps a server named like a flag from being read as one (both CLIs take it: `mcp get -- <name>`).
    assert_eq!(
        mcp_login_args("-x linear"),
        ["mcp", "login", "--", "-x linear"]
    );
}

/// A stored thread (sign-in needs its account), then Sign in on `server`.
fn stored_then_sign_in(
    thread: &Entity<super::ThreadView>,
    server: &str,
    cx: &mut VisualTestContext,
) {
    send(cx);
    wait_until(cx, "thread stored", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some())
    });
    let server = server.to_owned();
    thread.update(cx, |_, cx| cx.emit(ThreadViewEvent::McpSignIn(server)));
    cx.run_until_parked();
}

fn tab_names(ws: &Entity<super::Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    ws.read_with(cx, |ws, cx| {
        ws.terminals
            .iter()
            .filter_map(|p| p.read(cx).name.as_ref().map(|n| n.to_string()))
            .collect()
    })
}

#[gpui::test]
fn sign_in_opens_a_terminal_under_the_folder_account(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    stored_then_sign_in(&thread, "linear", cx);
    let record = f.account_dir.join("fake-mcp-login");
    wait_until(cx, "the fake ran mcp login", |_| record.exists());
    let text = std::fs::read_to_string(&record).expect("record");
    let project = std::fs::canonicalize(&f.project).expect("canonical project");
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        ["linear", project.to_str().expect("utf8")],
        "the login names the server and runs in the thread's folder, under acme's config dir"
    );
    assert!(tab_names(&ws, cx).contains(&"Sign in: linear".to_owned()));
}

#[gpui::test]
fn sign_in_refuses_an_account_the_folder_turned_off(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "thread stored", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some())
    });
    // The thread runs under "other", which the folder turned off: never sign in under either account.
    let mut off = f.config.clone();
    off.bindings[0].disabled = vec!["other".into()];
    ws.update(cx, |ws, _| ws.config = off);
    let sign_in = |cx: &mut VisualTestContext| {
        thread.update(cx, |t, cx| {
            if let Some(row) = t.thread.as_mut() {
                row.account_id = "other".into();
            }
            cx.emit(ThreadViewEvent::McpSignIn("linear".into()));
        });
        cx.run_until_parked();
    };
    sign_in(cx);
    wait_until(cx, "an error on the thread", |cx| {
        thread.read_with(cx, |t, _| t.error.is_some())
    });
    let error = thread.read_with(cx, |t, _| t.error.clone()).expect("error");
    assert!(error.contains("account 'other' is turned off"), "{error}");
    let before = tab_names(&ws, cx);
    assert!(!before.iter().any(|n| n.starts_with("Sign in")), "{before:?}");
    let other_login = f.project.parent().expect("parent").join(".claude-other/fake-mcp-login");
    assert!(!f.account_dir.join("fake-mcp-login").exists());
    assert!(!other_login.exists());

    // Another default alone no longer stops it: the sign-in runs under the thread's own account.
    ws.update(cx, |ws, _| ws.config = f.config.clone());
    sign_in(cx);
    wait_until(cx, "the fake ran mcp login as other", |_| other_login.exists());
    assert!(!f.account_dir.join("fake-mcp-login").exists());
}

#[gpui::test]
fn sign_in_offers_restart_after_the_terminal_exits(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    // In a Root, so the notice is really shown and its Restart can be clicked.
    let (ws, thread, cx) = open_thread_with(&f, true, cx);
    stored_then_sign_in(&thread, "linear", cx);
    // The exit watch polls on the executor's clock.
    wait_ticking(cx, "the restart offer", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.notices
                .iter()
                .any(|n| n.contains("linear") && n.contains("Restart"))
        })
    });
    let notes = |cx: &mut VisualTestContext| cx.update(|window, cx| crate::ui::toast::shown(window, cx));
    // The toast fades in place: the button is where it lands from the first frame.
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let at = cx.debug_bounds("toast-action").expect("the Restart button drawn").center();
    let offer = notes(cx).first().cloned().expect("the restart offer");
    assert!(thread.read_with(cx, |t, _| t.session.is_some()));
    cx.simulate_click(at, gpui::Modifiers::none());
    wait_until(cx, "the agent to end", |cx| {
        thread.read_with(cx, |t, _| t.session.is_none())
    });
    // The toast leaves at once (Rex).
    assert!(!notes(cx).contains(&offer), "the offer is gone");
}
