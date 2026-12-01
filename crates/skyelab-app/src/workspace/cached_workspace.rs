use gpui::{AppContext as _, Entity, IntoElement, ParentElement as _, Styled as _, Window, div};

/// Root's child: the workspace, cached only while a dialog is drawn, since a dialog's keystrokes re-render Root. Never
/// cached otherwise: a miss rebuilds every cached view under it, and anything in the workspace notifying misses it
/// (docs/gpui/redraw.md). The bool flips every frame while an accessibility client is attached.
pub(super) struct CachedWorkspace(pub(super) gpui::AnyView, pub(super) bool);

/// A workspace window's root view, as `windows.rs` builds every one (tests too).
pub(super) fn workspace_root(
    ws: Entity<super::Workspace>,
    window: &mut Window,
    cx: &mut gpui::Context<crate::ui::window_root::WindowRoot>,
) -> crate::ui::window_root::WindowRoot {
    let shell = cx.new(|_| CachedWorkspace(ws.into(), false));
    crate::ui::window_root(shell.into(), window, cx)
}

/// The largest f32 below 1: times any 8-bit channel it still rounds to that channel.
const NEXT_BELOW_ONE: f32 = 1.0 - f32::EPSILON / 2.0;

impl gpui::Render for CachedWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let workspace = if crate::ui::dialog_drawn(window, cx) {
            crate::ui::cached_view(
                self.0.clone(),
                gpui::StyleRefinement::default().size_full(),
                window,
            )
        } else {
            self.0.clone().into_any_element()
        };
        if !window.is_a11y_active() {
            return workspace;
        }
        // GPUI 0.3.14 doesn't re-emit a reused cached view's a11y nodes, and our dock skin caches every
        // panel, so a frame that redraws only some views would send a tree missing the rest. A cached view is reused
        // only while the opacity it is drawn at stays the same, so every other frame draws the workspace at the
        // next opacity below 1: no cache under it matches, and no pixel changes.
        self.1 = !self.1;
        div()
            .size_full()
            .opacity(if self.1 { NEXT_BELOW_ONE } else { 1.0 })
            .child(workspace)
            .into_any_element()
    }
}
