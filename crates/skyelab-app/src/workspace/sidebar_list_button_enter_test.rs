use super::focus_rig::{press, press_until, rig_with_threads};
use super::layout::ToggleRightPanel;
use super::panels::SidebarSection;
use crate::ui::dock::DockPlacement;
use gpui::TestAppContext;

#[gpui::test]
fn return_presses_a_button_inside_the_sidebar_list(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    cx.update(|window, _| window.activate_window());
    let sidebar = r.ws.read_with(cx, |ws, _| ws.sidebar.clone());
    sidebar.update(cx, |s, cx| {
        s.sections.insert(
            0,
            SidebarSection {
                title: "Probe".into(),
                items: Vec::new(),
                empty_title: "Empty".into(),
                empty_hint: "".into(),
                button: Some(("Probe toggle".into(), Box::new(ToggleRightPanel))),
                foldable: false,
                headless: false,
            },
        );
        s.rows_changed(cx);
    });
    cx.run_until_parked();
    let open = |cx: &mut gpui::VisualTestContext| {
        r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right))
    };
    let before = open(cx);
    press_until(cx, "tab", |n| n == "Probe toggle");
    press(cx, "enter");
    assert_ne!(open(cx), before, "Return on a focused button in the sidebar list did nothing");
}
