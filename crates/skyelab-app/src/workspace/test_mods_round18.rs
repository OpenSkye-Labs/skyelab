// The acceptance tests for round 18, kept out of test_mods.rs (its size cap); pulled in with include!.

// #252: the timeline and composer.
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

// #251: the right panel.
#[cfg(all(test, unix))]
mod panel_restore_floor_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod panel_sheet_close_button_test;
#[cfg(all(test, unix))]
mod changes_heading_row_test;
#[cfg(all(test, unix))]
mod surfaces_hints_test;
#[cfg(test)]
mod devices_order_test;
