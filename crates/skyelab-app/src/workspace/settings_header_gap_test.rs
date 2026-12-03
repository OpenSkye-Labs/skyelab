//! #254: Restore defaults sat 12 pt from the dialog's ×, one slip from closing Settings. They keep 16 pt apart with a
//! divider between them.

use super::threads_test::{fixture, open_workspace, setup};
use super::*;
use crate::settings::Section;
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;

#[gpui::test]
fn restore_defaults_keeps_clear_of_close(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (_ws, cx) = open_workspace(&f, cx);
    cx.dispatch_action(OpenSettingsSection {
        section: Section::General,
    });
    cx.run_until_parked();
    let snaps = cx.update(|window, _| snapshots(window));
    let by_id = |id: &str| {
        snaps
            .iter()
            .find(|s| s.path().last() == Some(&gpui::ElementId::Name(id.into())))
            .map(|s| s.bounds())
            .unwrap_or_else(|| panic!("{id} is drawn"))
    };
    let (restore, close) = (by_id("settings-restore"), by_id("settings-close"));
    assert!(
        close.left() - restore.right() >= gpui::px(16.),
        "Restore defaults {restore:?} sits {:?} from × {close:?}",
        close.left() - restore.right()
    );
    let divider = cx
        .debug_bounds("settings-header-divider")
        .expect("a divider parts them");
    assert!(divider.left() >= restore.right() && divider.right() <= close.left());
}
