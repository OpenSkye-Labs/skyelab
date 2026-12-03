// Round 18 (#251): the right panel.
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
