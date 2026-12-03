// The acceptance tests for #252, kept out of test_mods.rs (its size cap); pulled in with include!.

#[cfg(all(test, unix))] // the fake agent is a shell script
mod timeline_disclosure_anchor_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod sent_images_relaunch_test;
#[cfg(test)]
mod shell_outcome_test;
#[cfg(test)]
mod zero_count_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod model_picker_rail_test;
