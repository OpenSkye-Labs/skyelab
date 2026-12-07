// The focus-model test modules (docs/gpui/keyboard.md), split from test_mods.rs (its size cap); pulled in with
// include!, so they stay children of `workspace`.

#[cfg(all(test, unix))]
mod focus_kept_scroll_test;
#[cfg(all(test, unix))]
mod permission_focus_test;
#[cfg(all(test, unix))]
mod settings_sheet_focus_test;
#[cfg(all(test, unix))]
mod focus_landing_test;
#[cfg(all(test, unix))]
pub(crate) mod focus_walk_test;
#[cfg(all(test, unix))]
mod focus_rehome_test;
#[cfg(all(test, unix))]
mod launch_sheet_focus_test;
#[cfg(all(test, unix))]
mod modal_key_guard_test;
#[cfg(all(test, unix))]
mod changes_keys_test;
#[cfg(all(test, unix))]
mod changes_keys_shrink_test;
#[cfg(all(test, unix))]
mod env_menu_sheet_keys_test;
#[cfg(all(test, unix))]
mod sheet_closing_keys_test;
#[cfg(all(test, unix))] // the fake editor is a shell script
mod bottom_bar_test;
#[cfg(all(test, unix))]
mod status_bar_sheet_keys_test;
include!("test_mods_round16.rs");
include!("test_mods_round17.rs");
include!("test_mods_round18.rs");
include!("test_mods_round19.rs");
include!("test_mods_round20.rs");
include!("test_mods_round21.rs");
include!("test_mods_accounts.rs");
