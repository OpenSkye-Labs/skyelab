//! Issue #37: an approval shows its command once. A Bash ask with only a timeout or a background flag beyond its
//! command shows its description, not raw JSON; a tool row with a matching ask carries the ask's state, so the
//! timeline draws no second row for it, pending or answered.

use super::ask_detail::{Detail, PREVIEW_LINES, detail};
use super::shell_card::{approval_of, call_status, folded};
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
        edit_start: None,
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
    let none = json!({"command": "make deploy", "description": "Deploy", "timeout": 0});
    assert_eq!(
        detail(&ask(none, None), PREVIEW_LINES),
        Detail::Note("Deploy · timeout 0 s".into())
    );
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

/// Two calls with the same command asked in one turn: each ask goes to its own call, in order, and both fold.
#[test]
fn twin_calls_each_get_their_own_ask() {
    let first = call(deploy());
    let second = ToolItem {
        id: "toolu_2".into(),
        ..call(deploy())
    };
    let allowed = ask(deploy(), Some(Decision::AllowOnce));
    let denied = ApprovalItem {
        id: "perm-2".into(),
        ..ask(deploy(), Some(Decision::Deny))
    };
    let items: Items = vec![
        Item::Prompt("p".into()),
        Item::Tool(first.clone()),
        Item::Tool(second.clone()),
        Item::Approval(allowed.clone()),
        Item::Approval(denied.clone()),
    ]
    .into();
    assert_eq!(call_status(&items, &first, true), "Allowed once");
    assert_eq!(call_status(&items, &second, true), "Denied");
    assert!(folded(&items, &allowed) && folded(&items, &denied));
}

/// An ask for another tool with the same input, and a question or a plan, never fold into a call's row.
#[test]
fn only_the_same_tool_carries_an_ask() {
    let mcp = ToolItem {
        name: "mcp__srv__exec".into(),
        ..call(deploy())
    };
    let a = ask(deploy(), Some(Decision::AllowOnce));
    let items: Items = vec![Item::Prompt("p".into()), Item::Tool(mcp.clone()), Item::Approval(a.clone())].into();
    assert!(!folded(&items, &a));
    assert_eq!(call_status(&items, &mcp, true), "running");
    let raw = json!({"questions": [{"question": "Which?", "options": []}]});
    let question = ToolItem {
        name: skyelab_agent::QUESTION_TOOL.into(),
        result: Some("red".into()),
        ..call(raw.clone())
    };
    let answered = ApprovalItem {
        tool: skyelab_agent::QUESTION_TOOL.into(),
        ..ask(raw, Some(Decision::AllowOnce))
    };
    let items: Items = vec![
        Item::Prompt("p".into()),
        Item::Tool(question.clone()),
        Item::Approval(answered.clone()),
    ]
    .into();
    assert_eq!(call_status(&items, &question, true), "");
    assert!(!folded(&items, &answered));
}

/// Find in the thread lands on the call's row, not on the ask it hides.
#[test]
fn find_skips_a_folded_ask() {
    let a = ask(deploy(), Some(Decision::AllowOnce));
    let items: Items = vec![
        Item::Prompt("p".into()),
        Item::Tool(call(deploy())),
        Item::Approval(a),
    ]
    .into();
    let found = super::thread_find::matches(&items, "deploy", &|_, t| t.to_owned());
    assert!(!found.is_empty() && found.iter().all(|&ix| ix == 1), "{found:?}");
}

/// A finished turn: the call, its ask, the reply, the divider.
fn finished(a: &ApprovalItem) -> Items {
    vec![
        Item::Prompt("p".into()),
        Item::Tool(ToolItem {
            result: Some("ok".into()),
            ..call(deploy())
        }),
        Item::Approval(a.clone()),
        Item::Text("done".into()),
        Item::Done {
            is_error: false,
            duration_ms: 10,
            cost_usd: 0.0,
            total_usd: 0.0,
            usage: None,
            at_ms: Some(1),
            error: None,
            copied: false,
        },
    ]
    .into()
}

/// A rule's allow is never silent: while the folded turn hides its call's row, the ask keeps its own.
#[test]
fn a_rule_allow_keeps_its_row_while_the_call_is_folded() {
    use super::ask_approval::hidden_ask;
    let mut by_rule = ask(deploy(), Some(Decision::AllowOnce));
    by_rule.rule = Some("make *".into());
    let items = finished(&by_rule);
    assert!(!hidden_ask(&items, &by_rule, |_| false, false, false), "folded: its own row");
    assert!(hidden_ask(&items, &by_rule, |_| true, false, false), "opened: the call row says it");
    let clicked = ask(deploy(), Some(Decision::AllowOnce));
    let items = finished(&clicked);
    assert!(hidden_ask(&items, &clicked, |_| false, false, false), "a click folds with its call");
    let pending = ask(deploy(), None);
    let items: Items = vec![Item::Prompt("p".into()), Item::Tool(call(deploy())), Item::Approval(pending.clone())].into();
    assert!(!hidden_ask(&items, &pending, |_| true, false, false), "answered here: the card stays");
    assert!(hidden_ask(&items, &pending, |_| true, true, false), "answered in the dock");
}
