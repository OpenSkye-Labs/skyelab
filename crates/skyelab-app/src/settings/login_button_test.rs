//! #254: Accounts drew Log in as a filled button and Log in again as plain text. One action, one button family:
//! primary while signed out (the row's next step), outline otherwise, never a text-like ghost.

use super::accounts_card::login_variant;
use crate::ui::Variant;

#[test]
fn log_in_and_log_in_again_share_a_button_family() {
    assert_eq!(login_variant(true), Variant::Primary, "signed out");
    assert_eq!(
        login_variant(false),
        Variant::Outline,
        "signed in or not checked yet: Log in again"
    );
}
