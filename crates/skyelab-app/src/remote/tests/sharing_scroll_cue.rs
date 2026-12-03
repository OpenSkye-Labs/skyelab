//! #254: Sharing & access and Machines scroll in their own views, not the Settings body; cut by a short window they
//! fade at their foot like every other page.

use super::calls::sharing_workspace;
use super::*;

#[gpui::test]
fn clipped_sharing_and_machines_pages_show_a_scroll_cue(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(300.)));
    f.ws.update_in(cx, |ws, window, cx| {
        let tailnet = Arc::new(FakeTailnet::default());
        ws.set_environments(
            tailnet,
            None,
            skyelab_client::Options::default(),
            window,
            cx,
        )
    });
    for section in [
        crate::settings::Section::Sharing,
        crate::settings::Section::Machines,
    ] {
        cx.dispatch_action(crate::workspace::OpenSettingsSection { section });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("settings-body-fade-bottom").is_some(),
            "{section:?} runs past a 300 pt window with no fade at its foot"
        );
        assert!(
            cx.debug_bounds("settings-body-fade-top").is_none(),
            "{section:?} at its top fades nothing above"
        );
    }
}
