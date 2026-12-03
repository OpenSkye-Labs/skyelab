//! #260 item 4 in the app: the workspace's dock is always locked, and a tab's close × must still close its tab.

use super::focus_rig::rig_with_threads;
use crate::ui::dock::{BasePanel, DockPlacement, Panel};
use gpui::{
    AppContext as _, Context, FocusHandle, Focusable, IntoElement, Modifiers, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*,
};

struct Doc(FocusHandle);

impl Render for Doc {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.0).size_full()
    }
}

impl Focusable for Doc {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.0.clone()
    }
}

impl BasePanel for Doc {
    fn panel_name(&self) -> &'static str {
        "Doc"
    }
}

impl Panel for Doc {}

#[gpui::test]
fn the_x_closes_a_tab_in_the_apps_locked_dock(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    for _ in 0..2 {
        let doc = cx.update(|_, cx| cx.new(|cx| Doc(cx.focus_handle())));
        r.ws.update_in(cx, |ws, window, cx| ws.add_right_panel(doc, window, cx));
        cx.run_until_parked();
    }
    let count = |cx: &mut VisualTestContext| {
        r.ws.read_with(cx, |ws, cx| {
            ws.dock.read(cx).tabs(DockPlacement::Right).map_or(0, |g| g.panels.len())
        })
    };
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let before = count(cx);
    let at = cx
        .debug_bounds("dock-tab-close-1")
        .expect("PRECONDITION: the shown Doc tab draws its close ×");
    cx.simulate_click(at.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(count(cx), before - 1, "CLOSE_DEAD: the × left its tab open in the locked dock");
}
