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

struct ReadsAlign(std::rc::Rc<std::cell::Cell<Option<gpui::TextAlign>>>);

impl gpui::Render for ReadsAlign {
    fn render(&mut self, window: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        self.0.set(Some(window.text_style().text_align));
        gpui::div()
    }
}

fn align_under(rtl: bool, cx: &mut TestAppContext) -> Option<gpui::TextAlign> {
    use gpui::AppContext as _;
    super::test_support::setup(cx);
    cx.update(|cx| cx.set_global(super::window_root::Rtl(rtl)));
    let seen = std::rc::Rc::new(std::cell::Cell::new(None));
    let (_, vcx) = cx.add_window_view({
        let seen = seen.clone();
        move |window, cx| {
            let view = cx.new(|_| ReadsAlign(seen.clone()));
            super::window_root(view.into(), window, cx)
        }
    });
    vcx.run_until_parked();
    seen.get()
}

#[gpui::test]
fn a_right_to_left_system_right_aligns_the_windows_text(cx: &mut TestAppContext) {
    assert_eq!(align_under(true, cx), Some(gpui::TextAlign::Right));
}

#[gpui::test]
fn a_left_to_right_system_keeps_the_default(cx: &mut TestAppContext) {
    assert_eq!(align_under(false, cx), Some(gpui::TextAlign::Left));
}
