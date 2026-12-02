//! Acceptance (#159): a link to Accounts (a failed turn's, a binding prompt's) opens Settings on Accounts, whatever
//! page was open last; Cmd-, (OpenSettings) still reopens the last page. The status bar's account chip that #159
//! reported is gone (bottom bars redesign); the links send the same action.

use super::threads_test::{fixture, open_workspace, setup};
use super::*;
use crate::settings::Section;
use gpui::{TestAppContext, VisualTestContext};

fn open_section(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<Section> {
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        ws.settings_open
            .then(|| ws.settings.as_ref().map(|s| s.read(cx).section))
            .flatten()
    })
}

fn on_diffs_then_closed(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    cx.dispatch_action(OpenSettingsSection {
        section: Section::Diffs,
    });
    assert_eq!(open_section(ws, cx), Some(Section::Diffs));
    ws.update_in(cx, |ws, window, cx| ws.close_settings(window, cx));
    assert_eq!(open_section(ws, cx), None);
}

#[gpui::test]
fn open_settings_section_accounts_opens_accounts(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);

    on_diffs_then_closed(&ws, cx);
    cx.dispatch_action(OpenSettingsSection {
        section: Section::Accounts,
    });
    assert_eq!(open_section(&ws, cx), Some(Section::Accounts));
    ws.update_in(cx, |ws, window, cx| ws.close_settings(window, cx));

    on_diffs_then_closed(&ws, cx);
    cx.dispatch_action(OpenSettings);
    assert_eq!(open_section(&ws, cx), Some(Section::Diffs), "Cmd-, reopens the last page");
}
