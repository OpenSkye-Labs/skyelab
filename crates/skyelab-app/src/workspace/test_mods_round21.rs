// #329: composer drafts, history, rewind and voice.
#[cfg(all(test, unix))] // the fake agent is a shell script
mod suggest_prompt_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod edit_from_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod history_chips_test;
