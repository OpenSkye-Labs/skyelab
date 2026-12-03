// The acceptance tests for round 19 (#262), kept out of test_mods.rs (its size cap); pulled in with include!.

#[cfg(all(test, unix))] // the rig's fake agent is a shell script
mod nav_round19_test;
#[cfg(all(test, unix))] // the rig's fake agent is a shell script
mod nav_round19_review_test;
