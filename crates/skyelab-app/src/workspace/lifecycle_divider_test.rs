//! Acceptance (#334): lifecycle dividers. A model or effort change between turns is stored ahead of the next prompt and
//! drawn as one pill; every divider kind draws its words through the shared row; an interrupted turn draws "Run
//! interrupted" with a Retry that sends its prompt again.

use super::claude_folded_turns_test::{one_view, wait_until};
use super::thread_model::{Item, Record};
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use skyelab_agent::{Divider, Event, ModelPick};
use skyelab_core::Provider;
use skyelab_store::ModelChoice;
use std::path::Path;

fn bin() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh")
}

fn labels(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

fn records(store: &super::SharedStore, id: i64) -> Vec<Record> {
    crate::workspace::threads_test::stored_records(store, id)
}

fn turns_done(one: &super::claude_folded_turns_test::One, cx: &mut VisualTestContext) -> usize {
    one.view.read_with(cx, |v, _| {
        if v.turn_running() {
            return 0;
        }
        v.items
            .iter()
            .filter(|i| matches!(i, Item::Done { .. }))
            .count()
    })
}

#[gpui::test]
fn a_pick_change_between_turns_is_stored_ahead_of_the_next_prompt(cx: &mut TestAppContext) {
    let (one, cx) = one_view(cx, Provider::Claude, bin(), None);
    let send = |cx: &mut VisualTestContext| {
        one.view
            .update_in(cx, |v, window, cx| v.submit_remote("turn", window, cx))
            .expect("sent");
    };
    let pick = |model: &str, effort: &str, cx: &mut VisualTestContext| {
        one.view.update(cx, |v, cx| {
            v.pick_model(
                ModelChoice {
                    model: Some(model.into()),
                    effort: Some(effort.into()),
                },
                cx,
            )
        });
        cx.run_until_parked();
    };
    pick("opus", "high", cx);
    send(cx);
    // The fake answers a new session's first prompt twice (its scripted summary, then "turn").
    wait_until(cx, "the first turn", |cx| turns_done(&one, cx) == 2);
    // Picked away and back before sending: nothing changed for the next turn.
    pick("sonnet", "high", cx);
    pick("opus", "high", cx);
    send(cx);
    wait_until(cx, "the second turn", |cx| turns_done(&one, cx) == 3);
    // A real change: stored just before the third prompt.
    pick("sonnet", "low", cx);
    send(cx);
    wait_until(cx, "the third turn", |cx| turns_done(&one, cx) == 4);

    let id = one
        .view
        .read_with(cx, |v, _| v.thread.as_ref().map(|t| t.id))
        .expect("row");
    let stored = records(&one.store, id);
    let switches: Vec<(usize, &Divider)> = stored
        .iter()
        .enumerate()
        .filter_map(|(ix, r)| match r {
            Record::Agent(Event::Divider(d @ Divider::ModelSwitch { .. })) => Some((ix, d)),
            _ => None,
        })
        .collect();
    assert_eq!(switches.len(), 1, "one switch only: {stored:?}");
    let (at, switch) = switches[0];
    // Only rows nothing draws (the agent's answer to the model change) may land between it and its prompt.
    let next = stored[at + 1..]
        .iter()
        .find(|r| !matches!(r, Record::Agent(Event::Unknown(_))));
    assert!(
        matches!(next, Some(Record::Prompt(_))),
        "stored ahead of its prompt: {stored:?}"
    );
    let prompts_before = stored[..at]
        .iter()
        .filter(|r| matches!(r, Record::Prompt(_)))
        .count();
    assert_eq!(prompts_before, 2, "ahead of the third prompt");
    assert_eq!(
        switch,
        &Divider::ModelSwitch {
            from: ModelPick {
                // The alias names the version its run reported, as the chip does.
                model: "Opus 5.5".into(),
                effort: Some("High".into())
            },
            to: ModelPick {
                model: "Sonnet".into(),
                effort: Some("Low".into())
            },
        }
    );
    cx.run_until_parked();
    assert!(
        labels(cx).iter().any(|l| l == "Opus 5.5 High → Sonnet Low"),
        "the pill is drawn: {:?}",
        labels(cx)
    );
}

#[gpui::test]
fn every_divider_kind_draws_its_words(cx: &mut TestAppContext) {
    let (one, cx) = one_view(cx, Provider::Claude, bin(), None);
    let dividers = [
        Divider::NewSession,
        Divider::Forked,
        Divider::Compacted {
            before: Some(27_445),
            after: Some(1_192),
        },
        Divider::ModelSwitch {
            from: ModelPick {
                model: "Opus 4.6".into(),
                effort: None,
            },
            to: ModelPick {
                model: "Sonnet 4.6".into(),
                effort: None,
            },
        },
    ];
    one.view.update(cx, |v, cx| {
        v.push(&Record::Prompt("hi".into()), cx);
        for d in &dividers {
            v.push(&Record::Agent(Event::Divider(d.clone())), cx);
        }
    });
    cx.run_until_parked();
    let shown = labels(cx);
    for want in [
        "New session",
        "Forked from conversation",
        "Context compacted 27k → 1.2k tokens",
        "Opus 4.6 → Sonnet 4.6",
    ] {
        assert!(shown.iter().any(|l| l == want), "{want:?} not drawn: {shown:?}");
    }
}

#[gpui::test]
fn retry_on_an_interrupted_turn_sends_its_prompt_again(cx: &mut TestAppContext) {
    let (one, cx) = one_view(cx, Provider::Claude, bin(), None);
    one.view
        .update_in(cx, |v, window, cx| v.submit_remote("partial please", window, cx))
        .expect("started");
    wait_until(cx, "the turn was cut off", |cx| {
        one.view.read_with(cx, |v, _| {
            v.session.is_none() && v.items.iter().any(|i| matches!(i, Item::Interrupted))
        })
    });
    cx.run_until_parked();
    let shown = labels(cx);
    assert!(shown.iter().any(|l| l == "Run interrupted"), "{shown:?}");
    assert!(
        shown.iter().any(|l| l == "Retry the interrupted turn"),
        "Retry is a named control: {shown:?}"
    );
    let retry = cx
        .debug_bounds("interrupted-retry")
        .expect("Retry is drawn");
    cx.simulate_click(retry.center(), Modifiers::none());
    wait_until(cx, "the prompt went again", |cx| {
        one.view.read_with(cx, |v, _| {
            v.items
                .iter()
                .filter(|i| matches!(i, Item::Prompt(p) if p == "partial please"))
                .count()
                == 2
        })
    });
}

#[gpui::test]
fn a_clients_pick_change_on_a_follow_up_stores_the_switch(cx: &mut TestAppContext) {
    let (one, cx) = one_view(cx, Provider::Claude, bin(), None);
    one.view.update(cx, |v, cx| {
        v.pick_model(
            ModelChoice {
                model: Some("opus".into()),
                effort: Some("high".into()),
            },
            cx,
        )
    });
    cx.run_until_parked();
    one.view
        .update_in(cx, |v, window, cx| v.submit_remote("turn", window, cx))
        .expect("sent");
    wait_until(cx, "the first turn", |cx| turns_done(&one, cx) == 2);
    // Another machine's follow-up carries its own model and effort.
    let o = skyelab_protocol::TurnOptions {
        model: Some("sonnet".into()),
        effort: Some("low".into()),
        ..Default::default()
    };
    one.view
        .update_in(cx, |v, window, cx| v.submit_remote_with("turn", &o, window, cx))
        .expect("the client's send is taken");
    wait_until(cx, "the second turn", |cx| turns_done(&one, cx) == 3);
    let id = one
        .view
        .read_with(cx, |v, _| v.thread.as_ref().map(|t| t.id))
        .expect("row");
    let stored = records(&one.store, id);
    assert!(
        stored
            .iter()
            .any(|r| matches!(r, Record::Agent(Event::Divider(Divider::ModelSwitch { .. })))),
        "REMOTE_SWITCH_MISSING: {stored:?}"
    );
}
