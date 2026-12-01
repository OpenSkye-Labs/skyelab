//! #125: the consent question's body (what is sent, and that nothing is sent without a yes) is in the
//! accessibility tree, so a screen reader user can read what they agree to. Only the title and buttons were.

use super::{Consent, WHAT_IS_SENT, ask_if_needed};
use crate::ui::test_support::snapshots;
use gpui::{AppContext as _, Empty, TestAppContext, VisualTestContext, accesskit::Role};

#[gpui::test]
fn the_consent_dialogs_body_is_read_out(cx: &mut TestAppContext) {
    crate::ui::test_support::setup(cx);
    cx.update(|cx| {
        cx.set_global(Consent {
            settings: None,
            answer: None,
            asked: false,
        })
    });
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|_| Empty);
        crate::ui::window_root(view.into(), window, cx)
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.update(ask_if_needed);
    cx.run_until_parked();
    let labels: Vec<String> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(Role::Label))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|l| l == WHAT_IS_SENT),
        "WHAT_IS_SENT unread: {labels:?}"
    );
    assert!(
        labels
            .iter()
            .any(|l| l.starts_with("Nothing is sent unless you say yes")),
        "NOTHING_SENT unread: {labels:?}"
    );
}
