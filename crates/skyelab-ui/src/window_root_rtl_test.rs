//! The root right-aligns text when the system's language reads right to left, as the old kit's root did.

use super::window_root::{init_direction, is_rtl, locale_is_rtl};
use gpui::TestAppContext;

#[test]
fn right_to_left_languages_are_known_by_their_language_tag() {
    for rtl in ["ar", "ar-EG", "he_IL", "fa.UTF-8", "UR", "yi", "ckb-IQ", "iw"] {
        assert!(locale_is_rtl(rtl), "{rtl}");
    }
    for ltr in ["en", "en_US", "de-DE", "", "arn", "hea", "zh-Hans"] {
        assert!(!locale_is_rtl(ltr), "{ltr}");
    }
}

#[gpui::test]
fn test_runs_stay_left_to_right(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init_direction(cx);
        assert!(!is_rtl(cx));
    });
}
