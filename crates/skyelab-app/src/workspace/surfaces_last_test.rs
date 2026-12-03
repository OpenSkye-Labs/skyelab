//! #260 item 4: the "+" tab (Open a surface) sits after the last tab, as T3's and Zed's add button does: a tab the
//! right panel opens goes before it, never after.

use super::focus_rig::rig_with_threads;
use super::panels::TerminalsEmpty;
use crate::ui::dock::DockPlacement;
use gpui::{AppContext as _, TestAppContext};

#[gpui::test]
fn new_right_panel_tabs_open_before_the_plus(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    let surfaces = r.ws.read_with(cx, |ws, _| ws.surfaces.entity_id());
    for _ in 0..2 {
        let panel = cx.update(|_, cx| cx.new(TerminalsEmpty::new));
        r.ws.update_in(cx, |ws, window, cx| ws.add_right_panel(panel, window, cx));
        cx.run_until_parked();
        let (ids, active) = r.ws.read_with(cx, |ws, cx| {
            let group = ws.dock.read(cx).tabs(DockPlacement::Right).expect("the right group");
            let ids: Vec<u64> = group.panels.iter().map(|p| p.as_u64()).collect();
            (ids, group.active_ix)
        });
        assert_eq!(ids.last(), Some(&surfaces.as_u64()), "PLUS_FIRST: Open a surface isn't the last tab: {ids:?}");
        assert_eq!(active, ids.len() - 2, "the tab just opened is shown");
    }
}
