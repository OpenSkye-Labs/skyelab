//! Acceptance (#36): with two terminal tabs, each tab's close button names its own tab, so a screen reader user
//! can tell which one "Close" closes.

use super::threads_test::{add_rooted, test_backend};
use super::{NewTerminal, Workspace};
use crate::test_wait::wait_until;
use crate::ui::test_support::snapshots;
use gpui::{Role, TestAppContext};

#[gpui::test]
fn each_terminal_tabs_close_button_names_its_tab(cx: &mut TestAppContext) {
    cx.executor().allow_parking(); // real shells
    cx.update(|cx| {
        crate::settings::init(cx);
        skyelab_terminal::init(cx);
        super::init(cx);
    });
    let home = tempfile::tempdir().expect("tempdir");
    let folder = home.path().to_path_buf();
    let (ws, cx) = add_rooted(cx, |window, cx| {
        Workspace::new(folder, None, Default::default(), None, test_backend(), window, cx)
    });
    for n in 1..=2 {
        cx.dispatch_action(NewTerminal);
        wait_until(cx, "a terminal", |cx| {
            ws.read_with(cx, |ws, _| ws.terminals.len() == n)
        });
    }
    cx.run_until_parked();
    let mut closes: Vec<String> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(Role::Button))
        .filter_map(|s| s.label().map(str::to_owned))
        // The panel's own "Close terminal" (the focused pane) is another control.
        .filter(|l| l.starts_with("Close terminal: "))
        .collect();
    closes.sort();
    assert_eq!(closes.len(), 2, "a close button naming each tab: {closes:?}");
    assert_ne!(closes[0], closes[1], "the two share a name: {closes:?}");
}
