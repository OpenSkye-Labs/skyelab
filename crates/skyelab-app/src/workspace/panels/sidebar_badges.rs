//! A sidebar row's badges: a comparison group's count and a scheduled thread's pill.

use super::*;
use crate::ui::SkyeIcon;
use crate::workspace::dispatch;

/// A comparison group's "×3": shows or hides its threads under the row, without opening the Compare page.
pub(super) fn group_badge(
    count: usize,
    open: bool,
    group: i64,
    theme: &crate::ui::Theme,
) -> impl IntoElement {
    h_flex()
        .id(SharedString::from(format!("compare-badge-{group}")))
        .role(gpui::accesskit::Role::Button)
        .aria_label(format!("Comparison group, {count} threads"))
        .aria_expanded(open)
        .debug_selector(move || format!("compare-badge-{group}"))
        .flex_shrink_0()
        .h(gpui::px(18.))
        .px_1()
        .gap_0p5()
        .rounded(ui::RADIUS_SM)
        .bg(theme.foreground.opacity(0.07))
        .hover(|this| this.bg(theme.foreground.opacity(0.12)))
        .text_size(ui::META)
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(theme.muted_foreground)
        .child(format!("×{count}"))
        .child(
            Icon::new(if open {
                SkyeIcon::ChevronUp
            } else {
                SkyeIcon::ChevronDown
            })
            .size_3(),
        )
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            dispatch(
                Box::new(crate::workspace::compare::ToggleCompareGroup { group }),
                window,
                cx,
            )
        })
}

/// A thread a scheduled task started.
pub(super) fn scheduled_badge() -> ui::Pill {
    ui::Pill::new("Scheduled")
}
