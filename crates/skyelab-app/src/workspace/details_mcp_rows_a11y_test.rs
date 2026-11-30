//! #106: the MCP servers page names each server with its state as a group (not a live `Status` region, which would
//! re-read its Sign in button on every change), and a server's Sign in names the server it signs in to.

use super::script_form_fit::by_id;
use super::*;
use crate::ui::test_support::snapshots;
use crate::workspace::layout::ToggleThreadDetails;
use gpui::{Modifiers, Role};

#[gpui::test]
fn each_mcp_server_is_a_named_group_and_its_sign_in_names_it(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    std::fs::create_dir_all(&f.account_dir).expect("account dir");
    std::fs::write(
        f.account_dir.join("fake-mcp-status.json"),
        r#"[{"name":"linear","status":"connected","source":"user"},
            {"name":"docs-search","status":"needs-auth","source":"user"}]"#,
    )
    .expect("statuses");
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    let summary = by_id(cx, "MCP servers · 1 connected, 1 not").expect("summary row");
    cx.simulate_click(summary.center(), Modifiers::none());
    cx.run_until_parked();

    let nodes = cx.update(|window, _| snapshots(window));
    let named = |label: &str| {
        nodes
            .iter()
            .find(|s| s.label() == Some(label))
            .unwrap_or_else(|| panic!("NO_NODE: nothing named {label:?}"))
    };
    for row in ["linear: Connected", "docs-search: Needs sign-in"] {
        assert_eq!(named(row).role(), Some(Role::Group), "ROW_ROLE: {row}");
    }
    assert_eq!(
        named("Sign in to docs-search").role(),
        Some(Role::Button),
        "SIGN_IN_NAME"
    );
}
