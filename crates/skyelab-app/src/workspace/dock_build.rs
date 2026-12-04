//! The window's dock area as `Workspace::new` builds it: the center drawn uncached (`center_skin.rs`), the sidebar on
//! the left, the terminals at the bottom and the surfaces on the right, the last two closed, nothing draggable.

use super::*;

impl Workspace {
    pub(super) fn build_dock(
        center: &Entity<Center>,
        sidebar: &Entity<Sidebar>,
        terminals_empty: &Entity<TerminalsEmpty>,
        surfaces: &Entity<surfaces::SurfacesPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<DockArea>, std::rc::Rc<center_skin::CenterSkin>) {
        // Our dock skin, the center drawn uncached (`center_skin.rs`).
        let mut skins = None;
        let workspace = cx.weak_entity();
        let dock = cx.new(|cx| {
            let s = crate::ui::dock::Skin::new(cx);
            let ours = std::rc::Rc::new(center_skin::CenterSkin::new(
                s.clone(),
                center.entity_id(),
                workspace.clone(),
            ));
            skins = Some(ours.clone());
            DockArea::new("workspace", window, cx).with_renderer(ours)
        });
        let dock_skin = skins.expect("the dock area's constructor ran");
        dock.update(cx, |dock, cx| {
            let tabs = |panel, cx: &App| DockLayout::tabs().panel_view(panel, cx);
            dock.set_center(tabs(panel_handle(center.clone()), cx), window, cx);
            dock.set_dock(
                DockPlacement::Left,
                tabs(panel_handle(sidebar.clone()), cx),
                window,
                cx,
            );
            dock.set_dock_size(DockPlacement::Left, px(256.), window, cx);
            dock.set_dock(
                DockPlacement::Bottom,
                tabs(panel_handle(terminals_empty.clone()), cx),
                window,
                cx,
            );
            dock.set_dock_size(DockPlacement::Bottom, px(280.), window, cx);
            dock.toggle_dock(DockPlacement::Bottom, window, cx);
            dock.set_dock(
                DockPlacement::Right,
                tabs(panel_handle(surfaces.clone()), cx),
                window,
                cx,
            );
            dock.set_dock_size(DockPlacement::Right, layout::RIGHT_DEFAULT_W, window, cx);
            dock.toggle_dock(DockPlacement::Right, window, cx);
            // A tab dropped on the center would bring back a tab strip there; nothing is rearranged by dragging.
            dock.set_locked(true, window, cx);
        });
        (dock, dock_skin)
    }
}
