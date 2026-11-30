//! Acceptance (#49, #70): what a Lineage row says after its title. A running child: how long it has run, in T3's
//! compact form; one waiting on the user: what it waits for; one that finished its turn: Done, as the sidebar says.

use super::panels::Ask;
use super::thread::ChildLink;
use super::thread_details::lineage_trailing;
use crate::ui::Status;

fn link(status: Status, started_ms: i64, ask: Option<Ask>) -> ChildLink {
    ChildLink {
        id: 1,
        title: "Test plan for the parser".into(),
        status,
        started_ms,
        ask,
        ended_ms: None,
        ran_ms: None,
        cost_usd: None,
    }
}

#[test]
fn a_running_child_shows_its_elapsed_time() {
    let now = 10_000_000;
    let at = |secs: i64| lineage_trailing(&link(Status::Running, now - secs * 1000, None), now);
    assert_eq!(at(0), "0s");
    assert_eq!(at(12), "12s");
    assert_eq!(at(59), "59s");
    assert_eq!(at(60), "1m");
    assert_eq!(at(3 * 60 + 30), "3m");
    assert_eq!(at(90 * 60), "1.5h");
    assert_eq!(at(11 * 3600), "11h");
    let starting = lineage_trailing(&link(Status::Starting, now - 4000, None), now);
    assert_eq!(starting, "4s", "a starting child counts from its row too");
}

#[test]
fn a_child_waiting_on_the_user_says_what_for_and_how_long() {
    let now = 10_000_000;
    let says = |ask| lineage_trailing(&link(Status::Running, now - 5000, Some(ask)), now);
    assert_eq!(says(Ask::Approval), "Approval · 5s");
    assert_eq!(says(Ask::Input), "Input · 5s");
    assert_eq!(says(Ask::Plan), "Plan ready · 5s");
}

#[test]
fn a_finished_child_shows_its_duration_and_cost() {
    let now = 10_000_000;
    let done = |ran_ms, cost_usd| {
        let c = ChildLink {
            ended_ms: Some(1_200_000),
            ran_ms,
            cost_usd,
            ..link(Status::Idle, 1_000_000, None)
        };
        lineage_trailing(&c, now)
    };
    assert_eq!(done(Some(185_000), Some(0.62)), "Done · 3m · $0.62");
    assert_eq!(done(Some(12_000), Some(0.004)), "Done · 12s · <$0.01");
    assert_eq!(done(Some(12_000), None), "Done · 12s", "no cost known");
    assert_eq!(done(None, None), "Done", "no run time known");
    let failed = ChildLink {
        ended_ms: Some(1_012_000),
        ..link(Status::Failed, 1_000_000, None)
    };
    assert_eq!(lineage_trailing(&failed, now), "Failed");
}

#[test]
fn spawned_children_sit_under_subagents() {
    use super::thread_details::subagents_title;
    let kids = [link(Status::Running, 0, None), link(Status::Idle, 0, None)];
    assert_eq!(subagents_title(&kids), "Subagents · 1 running");
    assert_eq!(subagents_title(&kids[1..]), "Subagents");
}

#[test]
fn a_finished_child_says_done_as_the_sidebar_does() {
    let now = 10_000_000;
    let says = |status| lineage_trailing(&link(status, 0, None), now);
    assert_eq!(says(Status::Idle), "Done");
    assert_eq!(says(Status::Failed), "Failed");
    assert_eq!(says(Status::Interrupted), "Interrupted");
    assert_eq!(says(Status::Stopped), "Stopped");
}

#[test]
fn the_strip_says_what_waiting_children_need() {
    use super::thread_render::subagent_strip::waiting_label;
    let kid = |id, ask| ChildLink {
        id,
        ..link(Status::Running, 0, ask)
    };
    assert_eq!(waiting_label(&[kid(1, None)]), None, "nobody waits on the user");
    assert_eq!(
        waiting_label(&[kid(1, Some(Ask::Approval)), kid(2, None)]).as_deref(),
        Some("Subagent needs approval")
    );
    assert_eq!(
        waiting_label(&[kid(1, Some(Ask::Input))]).as_deref(),
        Some("Subagent needs input")
    );
    assert_eq!(
        waiting_label(&[kid(1, Some(Ask::Approval)), kid(2, Some(Ask::Approval))]).as_deref(),
        Some("2 subagents need approval")
    );
    assert_eq!(
        waiting_label(&[kid(1, Some(Ask::Approval)), kid(2, Some(Ask::Plan))]).as_deref(),
        Some("2 subagents need you")
    );
    let done = ChildLink {
        id: 3,
        ..link(Status::Idle, 0, Some(Ask::Approval))
    };
    assert_eq!(waiting_label(&[done]), None, "a finished child waits on nothing");
}

/// A child the parent messaged again: its row says how long it ran (two 12 s turns), not how long ago it was made.
#[test]
fn a_two_turn_childs_duration_is_how_long_it_ran() {
    use super::thread_details::load_links;
    use skyelab_agent::Event;
    use skyelab_agent::timeline::Record;
    use skyelab_store::{NewThread, Store};
    use std::path::Path;
    let new = |project_id, title| NewThread {
        project_id,
        title,
        cwd: Path::new("/p"),
        account_id: "a",
        status: "stopped",
    };
    let mut store = Store::open_in_memory().expect("store");
    let p = store.create_project("p", Path::new("/p")).expect("p").id;
    let parent = store.create_thread(&new(p, "parent")).expect("parent").id;
    let result = Record::Agent(Event::Result {
        is_error: false,
        duration_ms: 12_000,
        total_cost_usd: 0.1,
        result: Some("ok".into()),
        prompts: 1,
        usage: None,
        turn_cost_usd: Some(0.1),
    })
    .to_row()
    .1;
    let prompt = |t: &str| Record::Prompt(t.into()).to_row().1;
    let (t0, hour) = (1_700_000_000_000_i64, 3_600_000_i64);
    let child = store
        .import_thread(
            &new(p, "child"),
            "sess-two-turns",
            t0 + hour + 12_000,
            &[
                ("prompt", prompt("one"), t0),
                ("agent", result.clone(), t0 + 12_000),
                ("prompt", prompt("two"), t0 + hour),
                ("agent", result, t0 + hour + 12_000),
            ],
        )
        .expect("import")
        .expect("new")
        .id;
    store.set_thread_parent(child, Some(parent)).expect("link");
    let links = load_links(&store, parent).expect("links");
    let said = lineage_trailing(&links[0], t0 + 2 * hour);
    assert!(said.starts_with("Done · 24s"), "DURATION_IS_LIFETIME: {said}");
}
