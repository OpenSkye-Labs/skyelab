// #290: Usage, Scheduled tasks and side panel polish.
#[cfg(all(test, unix))] // uses publish_test's fixture (the fake gh is a shell script)
mod polish_290_test;
// #333: the code block header (file name or language, Wrap lines, Copy).
#[cfg(test)]
mod markdown_code_header_test;
// #324: composer attachments (T3 parity).
#[cfg(all(test, unix))] // the fake agent is a shell script
mod composer_tray_test;
#[cfg(all(test, unix))]
mod composer_folder_drop_test;
#[cfg(all(test, unix))]
mod composer_paste_inline_test;
