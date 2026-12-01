//! The window's workspace view, cached while a dialog is drawn, and kept whole in the accessibility tree.

use gpui::{IntoElement, ParentElement as _, Styled as _, Window, div};

/// Root's child: the workspace, as a cached view only while a dialog is drawn. A dialog in Root (the command palette)
/// re-renders Root on every keystroke and hover, which would re-render the workspace too. But a cached view misses on
/// any notify inside it and then rebuilds every cached view under it, so cached all the time, a side chat's streamed
/// delta rebuilt every timeline in the window (#144, docs/gpui/redraw.md). The bool flips every frame while an
/// accessibility client is attached.
pub(super) struct CachedWorkspace(pub(super) gpui::AnyView, pub(super) bool);

/// The largest f32 below 1: times any 8-bit channel it still rounds to that channel.
const NEXT_BELOW_ONE: f32 = 1.0 - f32::EPSILON / 2.0;

impl gpui::Render for CachedWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        // Uncached, a notify renders the workspace but leaves the cached views under it (timelines, dock panels)
        // reused; only a dialog's frames re-render Root without anything in the workspace changing.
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
