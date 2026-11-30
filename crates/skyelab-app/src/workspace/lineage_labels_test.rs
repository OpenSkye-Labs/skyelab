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
fn a_child_waiting_on_the_user_says_what_for() {
    let now = 10_000_000;
    let says = |ask| lineage_trailing(&link(Status::Running, now - 5000, Some(ask)), now);
    assert_eq!(says(Ask::Approval), "Approval");
    assert_eq!(says(Ask::Input), "Input");
    assert_eq!(says(Ask::Plan), "Plan ready");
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
