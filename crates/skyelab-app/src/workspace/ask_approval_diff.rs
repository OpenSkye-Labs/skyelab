//! A Write / Edit / MultiEdit approval's diff: as many rows as its box holds, and when the box or the preview cuts
//! some off, a fade, "N more lines not shown" and View all, so nothing is allowed unseen without a sign.

use super::super::ask_detail::{PREVIEW_LINES, Preview, ask_key, file_text, located, whole};
use super::super::diff_view;
use super::super::thread_items::ItemsView;
use super::super::thread_model::ApprovalItem;
use super::cut;
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::{h_flex, v_flex};
use gpui::{AnyElement, Context, IntoElement, SharedString, Window, div, prelude::*, px};

/// A Write / Edit / MultiEdit as T3 shows a file change: its size, then the first lines as the edit card draws them
/// (a line between MultiEdit's edits). Rows the box cuts off get a fade; those and any past the first
/// [`PREVIEW_LINES`] are counted in "N more lines not shown", with View all, right above the answers.
pub(super) fn approval_diff<V: ItemsView>(
    a: &ApprovalItem,
    p: Preview,
    root: Option<&std::path::Path>,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    let ask = ask_key(a);
    let cut = cut::cut(&format!("diff-{ask}"), window, cx);
    let theme = cx.theme();
    let mono = theme.mono_font_family.clone();
    let size = if a.tool == "Write" {
        h_flex().child(format!(
            "{} line{}",
            p.added,
            if p.added == 1 { "" } else { "s" }
        ))
    } else {
        h_flex()
            .gap_1()
            .child(
                div()
                    .text_color(ui::count_ink(theme, p.added as u64, theme.success))
                    .child(format!("+{}", p.added)),
            )
            .child(
                div()
                    .text_color(ui::count_ink(theme, p.removed as u64, theme.danger))
                    .child(format!("−{}", p.removed)),
            )
    }
    .font_family(mono.clone())
    .text_size(ui::META)
    .text_color(theme.muted_foreground)
    .when(p.replace_all, |d| d.child("· replaces every match"));
    let shown = p.lines.len();
    let breaks = p.breaks;
    let key = format!("approval:{ask}:{shown}");
    // The file is read only when the card first draws (the diff is kept by its key).
    let d = diff_view::prepared(&key, &a.summary, || {
        let file = file_text(&a.summary, root);
        located(a, PREVIEW_LINES, file.as_deref()).map_or(p.lines, |l| l.lines)
    });
    // One child per diff row (its divider inside it), so the box's children count its rows.
    let rows = (0..d.lines.len()).map(|ix| {
        v_flex()
            .when(breaks.contains(&ix), |r| {
                r.child(
                    diff_view::break_line(theme).debug_selector(|| "approval-diff-break".into()),
                )
            })
            // Wrapped, never clipped: what a long line hides past the edge would still be written.
            .child(diff_view::line_row(&d, ix, true, theme))
    });
    let lines = div()
        .relative()
        .rounded(ui::RADIUS)
        .border_1()
        .border_color(theme.border)
        .overflow_hidden()
        .child(
            cut.measure(v_flex())
                .id(SharedString::from(format!("approval-diff-{}", a.id)))
                .debug_selector(|| "approval-diff".into())
                .max_h(px(super::DETAIL_MAX_H))
                .overflow_y_scroll()
                .a11y_scroll_area()
                .bg(theme.background)
                .font_family(mono.clone())
                .text_size(theme.mono_font_size)
                .children(rows),
        )
        .children(cut.fade("approval-diff-fade", theme.background));
    let below = cut.below;
    // This card's own ask, never one looked up by id: an id can come round again.
    let part = cut::not_shown(
        &a.id,
        "diff",
        below + p.more,
        {
            let a = a.clone();
            move |this: &mut V, _, window, cx| {
                let file = file_text(&a.summary, this.files_root());
                if let Some(change) = whole(&a, file.as_deref()) {
                    cut::view_all(a.summary.clone(), change.lines, change.breaks, window, cx);
                }
            }
        },
        cx,
    );
    v_flex()
        .gap_1()
        .child(size)
        .child(lines)
        .children(part)
        .into_any_element()
}
