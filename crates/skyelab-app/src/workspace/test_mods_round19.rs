// The acceptance tests for round 19 (#260, the right panel), kept out of test_mods.rs (its size cap); pulled in
// with include!.

// #260 item 2: "Open turn N diff" lands on that turn.
#[cfg(all(test, unix))]
mod changes_turn_link_test;
// #260: the Changes tab's one header row, its clean-tree commit box, and Pull request… while signed out.
#[cfg(test)]
mod changes_one_header_test;
#[cfg(all(test, unix))] // uses publish_test's fixture (the fake gh is a shell script)
mod changes_clean_tree_test;
#[cfg(all(test, unix))]
mod changes_pr_signed_out_test;
