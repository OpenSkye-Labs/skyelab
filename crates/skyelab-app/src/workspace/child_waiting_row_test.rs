//! #145: a delegation row (the parent's "Waiting for a thread") whose child waits on the user says so, as the
//! parent's strip does ("Subagent needs approval"), instead of "running".

use super::panels::Ask;
use super::skyelab_tools::child_state;

#[test]
fn a_child_asking_for_approval_reads_as_waiting_for_approval() {
    assert_eq!(child_state(Some(Ask::Approval), "running", true), "waiting for approval");
}

#[test]
fn a_child_asking_a_question_reads_as_waiting_for_input() {
    assert_eq!(child_state(Some(Ask::Input), "running", true), "waiting for input");
}

#[test]
fn a_child_that_asks_nothing_keeps_the_calls_own_state() {
    assert_eq!(child_state(None, "running", true), "running");
    // A finished call doesn't speak for a child that asks later: a failed one reads "error" (found live).
    assert_eq!(child_state(Some(Ask::Approval), "", false), "");
    assert_eq!(child_state(Some(Ask::Approval), "error", false), "error");
}
