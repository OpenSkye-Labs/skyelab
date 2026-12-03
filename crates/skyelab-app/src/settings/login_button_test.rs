//! #254: Accounts drew Log in as a filled button and Log in again as plain text. One action, one button family:
//! primary while signed out (the row's next step), outline otherwise, never a text-like ghost.

use super::accounts_card::login_variant;
use crate::ui::Variant;

#[test]
fn log_in_and_log_in_again_share_a_button_family() {
    assert_eq!(login_variant(true, false), Variant::Primary, "signed out");
    assert_eq!(
        login_variant(false, true),
        Variant::Outline,
        "signed in: Log in again"
    );
    assert_eq!(
        login_variant(false, false),
        Variant::Outline,
        "not checked yet"
    );
}
