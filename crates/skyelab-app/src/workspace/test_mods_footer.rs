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
// #252 item 5 and #260 item 6: the footer's "…" overflow and the side chat's footer without a machine.
#[cfg(all(test, unix))]
mod composer_footer_overflow_test;
#[cfg(all(test, unix))]
mod composer_footer_overflow_draft_test;
#[cfg(all(test, unix))]
mod side_chat_no_machine_test;
#[cfg(all(test, unix))]
mod machines_polish_chip_test;
#[cfg(all(test, unix))]
mod composer_footer_more_keys_test;
// #287: the sent thread's branch chip opens the picker, and the "…" sits at the footer's start.
#[cfg(all(test, unix))]
mod footer_branch_sent_test;
