//! Acceptance (#252): a shell row's right end says how the command ended, not how it was allowed. A call that ran
//! after "Allow once" said **Allowed once ›** where a failed one says **failed ›**; the decision now shows in the
//! row's opened details. A denied call still says Denied, and a call waiting to run still shows its approval.

use super::shell_card::{shell_decision, shell_status};
use super::thread_model::{ApprovalItem, Item, Items, ToolItem};
use serde_json::json;
use skyelab_agent::Decision;

fn turn(decision: Decision, result: Option<&str>, is_error: bool) -> (Items, ToolItem) {
    let raw = json!({"command": "make deploy", "description": "Deploy"});
    let tool = ToolItem {
        id: "toolu_1".into(),
        name: "Bash".into(),
        input: raw.to_string(),
        raw: raw.clone(),
        result: result.map(str::to_owned),
        is_error,
        edit_start: None,
    };
    let ask = ApprovalItem {
        id: "perm-1".into(),
        tool: "Bash".into(),
        summary: "make deploy".into(),
        input: raw.to_string(),
        raw,
        decision: Some(decision),
        rule: None,
    };
    let items: Items = vec![
        Item::Prompt("go".into()),
        Item::Tool(tool.clone()),
        Item::Approval(ask),
    ]
    .into();
    (items, tool)
}

#[test]
fn an_allowed_call_that_ran_shows_its_outcome_not_the_allow() {
    let (items, tool) = turn(Decision::AllowOnce, Some("deployed"), false);
    assert_eq!(shell_status(&items, &tool, true), "", "nothing but the chevron for a success");
    assert_eq!(shell_decision(&items, &tool).as_deref(), Some("Allowed once"), "the details say it");
    let (items, tool) = turn(Decision::AllowThread, Some("deployed"), false);
    assert_eq!(shell_status(&items, &tool, true), "");
    assert_eq!(shell_decision(&items, &tool).as_deref(), Some("Allowed for this thread"));
}

#[test]
fn a_denied_or_waiting_call_keeps_its_approval_state() {
    let (items, tool) = turn(Decision::Deny, Some("denied"), true);
    assert_eq!(shell_status(&items, &tool, true), "Denied");
    let (items, tool) = turn(Decision::AllowOnce, None, false);
    assert_eq!(shell_status(&items, &tool, true), "Allowed once", "allowed and about to run");
}
