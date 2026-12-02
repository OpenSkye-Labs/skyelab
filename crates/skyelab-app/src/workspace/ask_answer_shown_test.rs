//! Acceptance (#175): an answered question's row says which option was picked, in the row and in its hover and name.

use super::claude_folded_turns_test::{one_view, wait_until};
use super::thread_model::{ApprovalItem, Item};
use crate::ui::test_support::snapshots;
use gpui::{TestAppContext, VisualTestContext};
use serde_json::json;
use skyelab_agent::{Decision, Mode};
use skyelab_core::Provider;
use std::path::Path;

fn fake() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh")
}

fn drawn(cx: &mut VisualTestContext, key: &str) -> String {
    super::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    super::shown_text::shown(key)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{key} is drawn"))
        .0
}

fn names(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

#[gpui::test]
fn the_answered_row_names_every_pick(cx: &mut TestAppContext) {
    let (one, cx) = one_view(cx, Provider::Claude, fake(), None);
    one.view.update(cx, |v, _| v.mode = Mode::Default);
    one.view
        .update_in(cx, |v, window, cx| v.submit_remote("question please", window, cx))
        .expect("started");
    let asked = |cx: &mut VisualTestContext| {
        one.view.read_with(cx, |v, _| {
            v.items.iter().find_map(|i| match i {
                Item::Approval(a) => Some((a.id.clone(), a.decision)),
                _ => None,
            })
        })
    };
    wait_until(cx, "the question", |cx| asked(cx).is_some());
    let id = asked(cx).expect("asked").0;
    one.view.update(cx, |v, cx| {
        v.pick(&id, 0, 1, false, cx); // SQLite
        v.pick(&id, 1, 0, true, cx); // Cache
        v.pick(&id, 1, 1, true, cx); // Queue
        v.submit_answers(&id, cx);
    });
    wait_until(cx, "the row to settle", |cx| {
        asked(cx).is_some_and(|(_, d)| d == Some(Decision::AllowOnce))
    });
    let full = "Which database? → SQLite\nWhich extras? → Cache, Queue";
    let names = names(cx);
    assert!(names.iter().any(|n| n == full), "the row's name holds each pick: {names:?}");
    assert_eq!(drawn(cx, &format!("settled-meta-{id}")), "Answered");
}

#[gpui::test]
fn one_answered_question_shows_its_pick_after_it(cx: &mut TestAppContext) {
    let (one, cx) = one_view(cx, Provider::Claude, fake(), None);
    one.view.update(cx, |v, cx| {
        v.items.push(Item::Prompt("p".into()));
        v.items.push(Item::Approval(ApprovalItem {
            id: "q-one".into(),
            tool: skyelab_agent::QUESTION_TOOL.into(),
            summary: String::new(),
            input: String::new(),
            raw: json!({
                "questions": [{"question": "Which layout?", "options": [
                    {"label": "Nested", "description": ""}, {"label": "Flat", "description": ""}
                ]}],
                "skyelab_picked": [["Nested"]],
            }),
            decision: Some(Decision::AllowOnce),
            rule: None,
        }));
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    assert_eq!(drawn(cx, "settled-meta-q-one"), "Answered: Nested");
    assert_eq!(drawn(cx, "settled-text-q-one"), "Which layout?");
    let names = names(cx);
    assert!(names.iter().any(|n| n == "Which layout? → Nested"), "{names:?}");
}
