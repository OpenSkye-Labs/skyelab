//! Issue #37: an approval shows its command once. A Bash ask with only a timeout or a background flag beyond its
//! command shows its description, not raw JSON; a tool row with a matching ask carries the ask's state, so the
//! timeline draws no second row for it, pending or answered.

use super::ask_approval::folded;
use super::ask_detail::{Detail, PREVIEW_LINES, detail};
use super::shell_card::{approval_of, call_status};
use super::thread_model::{ApprovalItem, Item, Items, ToolItem};
use serde_json::{Value, json};
use skyelab_agent::Decision;

fn ask(raw: Value, decision: Option<Decision>) -> ApprovalItem {
    ApprovalItem {
        id: "perm-1".into(),
        tool: "Bash".into(),
        summary: raw["command"].as_str().unwrap_or_default().into(),
        input: serde_json::to_string_pretty(&raw).expect("json"),
        raw,
        decision,
        rule: None,
    }
}

fn call(raw: Value) -> ToolItem {
    ToolItem {
        id: "toolu_p".into(),
        name: "Bash".into(),
        input: serde_json::to_string_pretty(&raw).expect("json"),
        raw,
        result: None,
        is_error: false,
    }
}

fn deploy() -> Value {
    json!({"command": "make deploy", "description": "Deploy the site", "timeout": 120000})
}

#[test]
fn a_timeout_shows_the_description_not_the_json() {
    assert_eq!(
        detail(&ask(deploy(), None), PREVIEW_LINES),
        Detail::Note("Deploy the site · timeout 2 min".into())
    );
    let bg = json!({"command": "npm run dev", "description": "Start the server", "run_in_background": true});
    assert_eq!(
        detail(&ask(bg, None), PREVIEW_LINES),
        Detail::Note("Start the server · runs in the background".into())
    );
    // Anything else still shows the whole input: nothing the agent asks for is hidden.
    let odd = json!({"command": "make deploy", "timeout": 120000, "dangerouslyDisableSandbox": true});
    assert_eq!(detail(&ask(odd, None), PREVIEW_LINES), Detail::Json);
    let bad = json!({"command": "make deploy", "timeout": "soon"});
    assert_eq!(detail(&ask(bad, None), PREVIEW_LINES), Detail::Json);
}

#[test]
fn a_tool_row_carries_its_ask_and_the_ask_row_folds_into_it() {
    for decision in [None, Some(Decision::AllowOnce), Some(Decision::Deny)] {
        let a = ask(deploy(), decision);
        let items: Items = vec![
            Item::Prompt("permit tool".into()),
            Item::Tool(call(deploy())),
            Item::Approval(a.clone()),
        ]
        .into();
        let Item::Tool(t) = &items[1] else {
            unreachable!()
        };
        assert_eq!(
            approval_of(&items, t).map(|a| a.decision),
            Some(decision),
            "{decision:?}"
        );
        assert!(folded(&items, &a), "{decision:?}: one row, not two");
    }
}

#[test]
fn an_ask_with_no_tool_row_keeps_its_own_row() {
    let a = ask(deploy(), Some(Decision::AllowOnce));
    let alone: Items = vec![Item::Prompt("permit".into()), Item::Approval(a.clone())].into();
    assert!(!folded(&alone, &a));
    // A tool row in an earlier turn is another call.
    let earlier: Items = vec![
        Item::Prompt("one".into()),
        Item::Tool(call(deploy())),
        Item::Prompt("two".into()),
        Item::Approval(a.clone()),
    ]
    .into();
    assert!(!folded(&earlier, &a));
    // Another command is another call.
    let other: Items = vec![
        Item::Prompt("p".into()),
        Item::Tool(call(json!({"command": "ls"}))),
        Item::Approval(a.clone()),
    ]
    .into();
    assert!(!folded(&other, &a));
}

/// What the tool row says once it carries its ask: the state while it waits, then what was decided and by whom.
#[test]
fn the_tool_row_says_what_was_decided() {
    let status = |decision: Option<Decision>, rule: Option<&str>, input: Value| {
        let mut a = ask(deploy(), decision);
        a.rule = rule.map(str::to_owned);
        let items: Items = vec![
            Item::Prompt("p".into()),
            Item::Tool(call(input)),
            Item::Approval(a.clone()),
        ]
        .into();
        let Item::Tool(t) = &items[1] else {
            unreachable!()
        };
        assert!(folded(&items, &a));
        call_status(&items, t, true)
    };
    assert_eq!(status(None, None, deploy()), "waiting for approval");
    assert_eq!(status(Some(Decision::AllowOnce), None, deploy()), "Allowed once");
    assert_eq!(
        status(Some(Decision::AllowThread), None, deploy()),
        "Allowed for this thread"
    );
    assert_eq!(status(Some(Decision::Deny), None, deploy()), "Denied");
    assert_eq!(
        status(Some(Decision::AllowOnce), Some("make *"), deploy()),
        "Allowed by project rule · make *"
    );
    // Codex's ask carries more fields than its call: the same command is the same call.
    assert_eq!(
        status(Some(Decision::AllowOnce), None, json!({"command": "make deploy"})),
        "Allowed once"
    );
    // No ask: running, or cut off when its agent is gone.
    let plain: Items = vec![Item::Prompt("p".into()), Item::Tool(call(deploy()))].into();
    let Item::Tool(t) = &plain[1] else {
        unreachable!()
    };
    assert_eq!(call_status(&plain, t, true), "running");
    assert_eq!(call_status(&plain, t, false), "interrupted");
}

/// The same command twice in a turn: an ask belongs to the call right before it, never to an earlier one.
#[test]
fn an_ask_belongs_to_the_nearest_call() {
    let first = ToolItem {
        id: "toolu_1".into(),
        result: Some("ok".into()),
        ..call(deploy())
    };
    let a = ask(deploy(), Some(Decision::Deny));
    let items: Items = vec![
        Item::Prompt("p".into()),
        Item::Tool(first.clone()),
        Item::Tool(call(deploy())),
        Item::Approval(a.clone()),
    ]
    .into();
    assert_eq!(approval_of(&items, &first).map(|a| a.id.as_str()), None);
    assert_eq!(call_status(&items, &first, true), "");
    let Item::Tool(second) = &items[2] else {
        unreachable!()
    };
    assert_eq!(call_status(&items, second, true), "Denied");
}
