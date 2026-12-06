// A thread runs under its own account (2026-12-06), included by `test_mods.rs`.
#[cfg(all(test, unix))] // the fake agent is a shell script
mod accounts_resume_test;
#[cfg(all(test, unix))] // the fake gh is a shell script
mod accounts_thread_git_test;
#[cfg(test)]
mod providers_open_account_test;
