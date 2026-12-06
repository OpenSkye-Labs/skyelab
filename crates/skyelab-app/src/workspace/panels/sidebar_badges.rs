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

/// Line 1's badges at their drawn widths, each with its `gap_1p5`: the pin icon, the group's "×N" pill with its
/// chevron (`px_1`, `gap_0p5`) and the Scheduled pill (`px_1p5`).
pub(super) fn badges_width(
    pinned: bool,
    group: Option<usize>,
    scheduled: bool,
    window: &gpui::Window,
) -> gpui::Pixels {
    let meta = super::sidebar_meta::meta_width;
    [
        pinned.then(|| gpui::px(12. + 6.)),
        group.map(|count| meta(&format!("×{count}"), window) + gpui::px(8. + 2. + 12. + 6.)),
        scheduled.then(|| meta("Scheduled", window) + gpui::px(12. + 6.)),
    ]
    .into_iter()
    .flatten()
    .fold(gpui::px(0.), |a, b| a + b)
}
