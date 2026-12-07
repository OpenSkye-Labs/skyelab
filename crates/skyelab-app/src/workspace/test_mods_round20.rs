// #290: Usage, Scheduled tasks and side panel polish.
#[cfg(all(test, unix))] // uses publish_test's fixture (the fake gh is a shell script)
mod polish_290_test;
#[cfg(all(test, unix))]
mod message_row_actions_test;
// #333: the code block header (file name or language, Wrap lines, Copy).
#[cfg(test)]
mod markdown_code_header_test;
// #339: selecting in a code block that scrolls sideways.
#[cfg(all(test, unix))] // the timeline's fake agent is a shell script
mod markdown_code_select_test;
// #324: composer attachments (T3 parity).
#[cfg(all(test, unix))] // the fake agent is a shell script
mod composer_tray_test;
#[cfg(all(test, unix))]
mod composer_folder_drop_test;
#[cfg(all(test, unix))]
mod composer_paste_inline_test;
// #335: chat body parity (the plan card's title and actions, subagent panel, viewed images).
#[cfg(all(test, unix))] // the fake agent is a shell script
mod plan_card_335_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod viewed_images_335_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod subagent_panel_335_test;
// #326: sent messages draw their chips.
#[cfg(all(test, unix))] // the fake agent is a shell script
mod sent_chips_326_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod sent_chips_review_test;
#[cfg(all(test, unix))] // waits on the test clock with `wait_ticking`, unix only
mod remote_sent_chips_test;
// #348: sent chips follow-ups.
#[cfg(all(test, unix))] // the fake agent is a shell script
mod sent_chips_348_test;
#[cfg(all(test, unix))] // waits on the test clock with `wait_ticking`, unix only
mod remote_sent_348_test;
