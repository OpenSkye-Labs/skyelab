// The acceptance tests for round 19, kept out of test_mods.rs (its size cap); pulled in with include!.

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
// #251 (left by #257): the branch's PR title in the Changes header, and each Devices row's buttons.
#[cfg(all(test, unix))] // the fake agent and the fake gh are shell scripts
mod changes_pr_title_test;
#[cfg(all(test, unix))] // the fake adb and xcrun are shell scripts
mod devices_variants_test;
// #260 item 3, #289.1: a long line in an Edit card wraps.
#[cfg(all(test, unix))] // the fake agent is a shell script
mod diff_view_wrap_test;
// #260 item 4: the "+" tab stays last.
#[cfg(all(test, unix))]
mod surfaces_last_test;
// #260 item 5: Devices' actions and its shut-down group.
#[cfg(test)]
mod devices_actions_order_test;
#[cfg(test)]
mod devices_shut_down_group_test;
// #260 item 6: the side chat's header and footer.
#[cfg(all(test, unix))] // the fake agent is a shell script
mod side_chat_header_test;
// #260 item 4: a tab's × closes it in the app's locked dock.
#[cfg(all(test, unix))]
mod tab_close_locked_test;

// #262: navigation.
#[cfg(all(test, unix))] // the rig's fake agent is a shell script
mod nav_round19_test;
#[cfg(all(test, unix))] // the rig's fake agent is a shell script
mod nav_round19_review_test;
// #289.2: a waiting ask's card draws no Interrupt beside the composer's.
#[cfg(all(test, unix))] // the fake agent is a shell script
mod approval_one_interrupt_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod approval_draft_interrupt_test;
