//! A Write / Edit / MultiEdit approval's diff: as many rows as its box holds, and when the box or the preview cuts
//! some off, a fade, "N more lines not shown" and View all, so nothing is allowed unseen without a sign.

use super::super::ask_detail::{PREVIEW_LINES, Preview, file_text, located, whole};
use super::super::diff_view;
use super::super::diff_viewer::DiffViewer;
use super::super::thread_items::ItemsView;
use super::super::thread_model::{ApprovalItem, Item};
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::TestSupportExt as _;
use crate::ui::{h_flex, v_flex};
use gpui::{
    AnyElement, App, Context, Focusable as _, IntoElement, ScrollHandle, SharedString, Window, div,
    prelude::*, px,
};

/// How tall the diff gets before it scrolls (T3's `max-h-40`), so the answers stay in view.
const DETAIL_MAX_H: f32 = 160.;

/// How many of the diff box's rows end below its bottom edge, counted from its first row (so scrolling doesn't
/// change it): what the box cuts off. 0 before it is laid out.
fn rows_below(h: &ScrollHandle) -> usize {
    let Some(first) = h.bounds_for_item(0) else {
        return 0;
    };
    let edge = first.top() + h.bounds().size.height + px(0.5);
    (0..h.children_count())
        // The scroll area's own zero-height child is no row.
        .filter(|&ix| {
            h.bounds_for_item(ix)
                .is_some_and(|b| b.size.height > px(0.) && b.bottom() > edge)
        })
        .count()
}

/// What the card says above its answers when it holds only a part of the change (empty when it holds all of it).
pub(super) fn not_shown_text(lines: usize) -> String {
    match lines {
        0 => String::new(),
        1 => "1 more line not shown".into(),
        n => format!("{} more lines not shown", thousands(n)),
    }
}

/// A Write / Edit / MultiEdit as T3 shows a file change: its size, then the first lines as the edit card draws them
/// (a line between MultiEdit's edits). Whenever a line isn't on screen (past the box's height, or past the first
/// [`PREVIEW_LINES`]), a fade marks the cut and "N more lines not shown" with View all sits above the answers.
pub(super) fn approval_diff<V: ItemsView>(
    a: &ApprovalItem,
    p: Preview,
    root: Option<&std::path::Path>,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    // The box's rows as last laid out: overflow is known only after layout, so the first draw asks for one more
    // frame (below).
    // Keyed by the ask's input too: an id can come round again (a provider counting its requests), and a new ask must
    // never show or measure an older one's lines.
    let ask = format!("{}:{:x}", a.id, {
        use std::hash::{Hash as _, Hasher as _};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        a.input.hash(&mut h);
        h.finish()
    });
    let scroll = window
        .use_keyed_state(
            SharedString::from(format!("approval-diff-scroll-{ask}")),
            cx,
            |_, _| ScrollHandle::new(),
        )
        .read(cx)
        .clone();
    let below = rows_below(&scroll);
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
                    .text_color(ui::ink(theme, theme.success))
                    .child(format!("+{}", p.added)),
            )
            .child(
                div()
                    .text_color(ui::ink(theme, theme.danger))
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
    // Until its rows are laid out (once; an empty diff has none to wait for).
    if scroll.children_count() == 0 && !d.lines.is_empty() {
        window.request_animation_frame();
    }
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
            v_flex()
                .id(SharedString::from(format!("approval-diff-{}", a.id)))
                .debug_selector(|| "approval-diff".into())
                .track_scroll(&scroll)
                .max_h(px(DETAIL_MAX_H))
                .overflow_y_scroll()
                .a11y_scroll_area()
                .bg(theme.background)
                .font_family(mono.clone())
                .text_size(theme.mono_font_size)
                .children(rows),
        )
        // T3's fade at a cut: the box holds more than it shows.
        .when(below > 0, |d| {
            d.child(
                div()
                    .debug_selector(|| "approval-diff-fade".into())
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(28.))
                    .bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(theme.background.opacity(0.), 0.),
                        gpui::linear_color_stop(theme.background, 1.),
                    )),
            )
        });
    let id = a.id.clone();
    let hidden = below + p.more;
    // Said plainly whenever the card holds only a part, in words a screen reader reads too: the rest is one click
    // away, never an allow on lines the card gives no sign of.
    let part = (hidden > 0).then(|| {
        let said = not_shown_text(hidden);
        h_flex()
            .gap_2()
            .text_size(ui::META)
            .text_color(theme.muted_foreground)
            .child(
                div()
                    .id(SharedString::from(format!("approval-not-shown-{}", a.id)))
                    .debug_selector(|| "approval-not-shown".into())
                    .test_support()
                    .role(gpui::accesskit::Role::Label)
                    .aria_label(said.clone())
                    .child(said),
            )
            .child(
                Button::new(SharedString::from(format!("approval-view-all-{}", a.id)))
                    .debug_selector(|| "approval-view-all".into())
                    .ghost()
                    .xsmall()
                    .label("View all")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let a = this.items().iter().find_map(|i| match i {
                            Item::Approval(a) if a.id == id => Some(a),
                            _ => None,
                        });
                        let root = this.files_root();
                        if let Some((path, change)) = a.and_then(|a| {
                            let file = file_text(&a.summary, root);
                            Some((a.summary.clone(), whole(a, file.as_deref())?))
                        }) {
                            view_all(path, change, window, cx);
                        }
                    })),
            )
    });
    v_flex()
        .gap_1()
        .child(size)
        .child(lines)
        .children(part)
        .into_any_element()
}

/// `2000` as `2,000`.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The whole change in a dialog, so a 2,000-line Write is all there to read before it is allowed. The viewer has the
/// focus, so the keyboard reads it at once.
fn view_all(path: String, change: Preview, window: &mut Window, cx: &mut App) {
    let viewer = cx.new(|cx| DiffViewer::new(&path, change.lines, change.breaks, cx));
    let focus = viewer.focus_handle(cx);
    let height = window.viewport_size().height * 0.7;
    crate::ui::open_dialog(window, cx, move |dialog, _, _| {
        dialog.w(px(960.)).title(path.clone()).child(
            div()
                .debug_selector(|| "approval-view-all-dialog".into())
                .w_full()
                .h(height)
                .child(viewer.clone()),
        )
    });
    window.focus(&focus, cx);
}
