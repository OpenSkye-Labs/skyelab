// The acceptance tests for #236, #235 and #238, kept out of test_mods.rs (its size cap); pulled in with include!.

#[cfg(all(test, unix))] // the fake agent is a shell script
mod account_chip_meter_test;
#[cfg(all(test, unix))]
mod status_open_focus_test;
#[cfg(all(test, unix))]
mod open_changes_focus_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod branch_chip_floor_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod changes_signin_note_test;
#[cfg(all(test, unix))]
mod diff_row_ring_test;
#[cfg(all(test, unix))]
mod status_bar_keys_test;
#[cfg(test)]
mod dock_open_fade_test;
#[cfg(test)]
mod dock_first_open_fade_test;
