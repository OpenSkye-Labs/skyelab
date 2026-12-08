// Test modules of `composer.rs`, included there (`include!`) so they stay in its module.
#[cfg(all(test, unix))] // the fake agent is a shell script
#[path = "composer_inline_test.rs"]
mod composer_inline_test;
#[cfg(test)]
#[path = "composer_keys_context_test.rs"]
mod composer_keys_context_test;
#[cfg(test)]
#[path = "composer_mentions_test.rs"]
mod composer_mentions_test;
#[cfg(test)]
#[path = "composer_menu_test.rs"]
mod composer_menu_test;
#[cfg(all(test, unix))]
#[path = "composer_paste_test.rs"]
mod composer_paste_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
#[path = "composer_press_test.rs"]
mod composer_press_test;
#[cfg(test)]
#[path = "composer_queue_test.rs"]
pub(in crate::workspace) mod composer_queue_test;
#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "composer_restore_test.rs"]
mod composer_restore_test;
#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "composer_review_test.rs"]
mod composer_review_test;
#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "cite_review_test.rs"]
mod cite_review_test;
#[cfg(all(test, unix))]
#[path = "composer_swap_test.rs"]
mod composer_swap_test;
#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "context_chips_test.rs"]
mod context_chips_test;
#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "live_rebind_test.rs"]
mod live_rebind_test;
#[cfg(all(test, unix))] // the fake agents and gh are shell scripts
#[path = "mentions_test.rs"]
mod mentions_test;
#[cfg(all(test, unix))] // the fake agents and gh are shell scripts
#[path = "mentions_review_test.rs"]
mod mentions_review_test;
#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "model_picker_keys_test.rs"]
mod model_picker_keys_test;
#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "prompt_stash_test.rs"]
mod prompt_stash_test;
#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "quote_selection_test.rs"]
mod quote_selection_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
#[path = "send_shortcut_test.rs"]
mod send_shortcut_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
#[path = "composer_rich_text_test.rs"]
mod composer_rich_text_test;
#[cfg(test)]
#[path = "side_commands_test.rs"]
mod side_commands_test;
#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "stash_account_test.rs"]
mod stash_account_test;
#[cfg(all(test, unix))] // the fake agents and gh are shell scripts
#[path = "mentions_followups_test.rs"]
mod mentions_followups_test;
#[cfg(all(test, unix))] // the fake agents and gh are shell scripts
#[path = "mentions_followups_review_test.rs"]
mod mentions_followups_review_test;
