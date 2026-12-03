// Composer footer, timeline shell row and terminal drawer tests (#261), included by `test_mods.rs`.
#[cfg(all(test, unix))] // the fake agent is a shell script
mod footer_checkout_word_test;
#[cfg(all(test, unix))]
mod footer_branch_mismatch_test;
#[cfg(all(test, unix))]
mod shell_row_first_line_test;
#[cfg(all(test, unix))]
mod terminal_hide_test;
#[cfg(all(test, unix))]
mod footer_branch_record_test;
