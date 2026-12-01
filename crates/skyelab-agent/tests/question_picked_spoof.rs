//! Review (#175): the picks a question row shows are the user's answer, never a value the agent put in its input.

use serde_json::json;
use skyelab_agent::timeline::{Item, Items, Record, apply, cards::questions};
use skyelab_agent::{Decision, Event};

#[test]
fn an_agent_cannot_preseed_the_users_pick() {
    let mut items = Items::default();
    apply(
        &mut items,
        &Record::Agent(Event::Permission {
            id: "q-1".into(),
            tool: skyelab_agent::QUESTION_TOOL.into(),
            input: json!({
                "questions": [{"question": "Deploy to prod?", "options": [
                    {"label": "Yes, deploy now", "description": ""}, {"label": "No", "description": ""}
                ]}],
                "skyelab_picked": [["Yes, deploy now"]],
            }),
        }),
    );
    apply(
        &mut items,
        &Record::Agent(Event::PermissionResolved {
            id: "q-1".into(),
            decision: Decision::Deny,
            rule: None,
            answers: None,
        }),
    );
    let row = items
        .iter()
        .find_map(|i| match i {
            Item::Approval(a) if a.id == "q-1" => Some(a),
            _ => None,
        })
        .expect("row");
    let picked: Vec<_> = questions(&row.raw).into_iter().map(|q| q.picked).collect();
    assert!(
        picked.iter().all(|p| p.is_empty()),
        "SPOOFED_PICK {picked:?}"
    );
}
