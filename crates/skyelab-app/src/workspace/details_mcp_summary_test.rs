//! #41: the details card folds its MCP servers into one summary row ("MCP servers · 14 connected, 12 not") that
//! opens the full list; only a server that needs you (sign-in, a failure) gets its own row on the card. Once the agent
//! stopped, the row says so instead of listing every server as Stopped.

use super::script_form_fit::by_id;
use super::thread::Stop;
use super::*;
use crate::workspace::layout::ToggleThreadDetails;
use gpui::Modifiers;

/// The card's MCP rows carry their spoken label as a debug selector.
fn shown(cx: &mut VisualTestContext, label: &str) -> bool {
    by_id(cx, label).is_some()
}

#[gpui::test]
fn the_card_folds_mcp_servers_into_one_row(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    std::fs::create_dir_all(&f.account_dir).expect("account dir");
    let mut servers: Vec<String> = (0..14)
        .map(|i| format!(r#"{{"name":"local-{i}","status":"connected","source":"user"}}"#))
        .collect();
    servers.extend((0..11).map(|i| {
        format!(r#"{{"name":"claude.ai App {i}","status":"needs-auth","source":"claudeai"}}"#)
    }));
    servers.push(r#"{"name":"linear","status":"needs-auth","source":"user"}"#.into());
    std::fs::write(
        f.account_dir.join("fake-mcp-status.json"),
        format!("[{}]", servers.join(",")),
    )
    .expect("statuses");
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();

    assert!(
        shown(cx, "MCP servers · 14 connected, 12 not"),
        "NO_SUMMARY: the card has no folded MCP row"
    );
    assert!(
        !shown(cx, "local-3: Connected"),
        "LISTED_ALL: a connected server has its own row on the card"
    );
    assert!(
        shown(cx, "linear: Needs sign-in"),
        "ATTENTION_HIDDEN: the server that needs sign-in keeps its row"
    );

    let summary = by_id(cx, "MCP servers · 14 connected, 12 not").expect("summary row");
    cx.simulate_click(summary.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        shown(cx, "local-3: Connected") && shown(cx, "claude.ai App 0: Not connected"),
        "FULL_LIST: the summary opens every server"
    );

    // #125: the sub-page's back row says what it does, not only the page's title.
    let back_names: Vec<String> = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .filter(|s| s.path().last() == Some(&"details-back".into()))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert_eq!(back_names, ["Back: MCP servers"], "BACK_NAME");

    thread.update_in(cx, |t, window, cx| t.stop(&Stop, window, cx));
    wait_until(cx, "the session to stop", |cx| {
        thread.read_with(cx, |t, _| t.session.is_none())
    });
    let back = by_id(cx, "details-back").expect("back row");
    cx.simulate_click(back.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        shown(cx, "MCP servers · agent stopped"),
        "STOPPED_ROW: after Stop the folded row says the agent stopped"
    );
}
