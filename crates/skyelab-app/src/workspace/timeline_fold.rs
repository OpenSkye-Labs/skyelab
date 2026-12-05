//! A finished turn's fold header, "Worked for 4m 20s ›". The rules (which rows fold, where the header goes) are
//! shared with the phone in `skyelab_agent::timeline::fold`.

use super::thread_items::ItemsView;
use super::thread_model::Item;
use super::timeline_text::divider_text;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{AnyElement, Context, SharedString, div, prelude::*};
pub(super) use skyelab_agent::timeline::fold::{
    files_key, fold_head, fold_key, folded_by, reply_of, rows_of, turn_start,
};

/// Row `ix` as its turn's fold shows it: hidden while folded, under the "Worked for …" header when it is the first
/// folded row, as drawn by `row` otherwise. A finished turn with nothing to fold still gets its "Worked for …" line
/// above its reply, so every turn reads the same way (its divider row then draws nothing).
pub(super) fn fold_row<V: ItemsView>(
    this: &mut V,
    ix: usize,
    row: impl FnOnce(&mut V, &mut Context<V>) -> AnyElement,
    cx: &mut Context<V>,
) -> AnyElement {
    let items = this.items();
    let Some(done) = folded_by(items, ix) else {
        let plain = reply_of(items, ix)
            .filter(|&done| fold_head(items, done).is_none() && !is_failed(&items[done]))
            .map(|done| header(&items[done], None, cx));
        return match plain {
            Some(head) => v_flex()
                .w_full()
                .child(head)
                .child(row(this, cx))
                .into_any_element(),
            None => row(this, cx),
        };
    };
    let key = fold_key(items, done);
    let open = this.is_expanded(&key);
    let header =
        (fold_head(items, done) == Some(ix)).then(|| header(&items[done], Some((open, key)), cx));
    let body = open.then(|| row(this, cx));
    v_flex()
        .w_full()
        .children(header)
        .children(body)
        .into_any_element()
}

/// A turn that ended in an error or a stop: its divider says so after its rows.
fn is_failed(done: &Item) -> bool {
    matches!(done, Item::Done { is_error: true, .. })
}

/// Whether the finished turn ending at row `done` drew its "Worked for …" line above a row: above its folded work,
/// or above its reply. Its divider row then shows only the turn's changed files.
pub(super) fn headed(items: &super::thread_model::Items, done: usize) -> bool {
    !is_failed(&items[done])
        && (fold_head(items, done).is_some()
            || (turn_start(items, done)..done).any(|j| reply_of(items, j) == Some(done)))
}

/// The turn line's token and cost items' line height: the line's box is one line tall.
const META_LINE: gpui::Pixels = gpui::px(18.);

/// T3's turn row: "Worked for 3m 14s ›", then the turn's tokens and cost in a fainter tone. With `fold` (open, key) it
/// opens or folds the turn's work; without it the turn had nothing to fold and the line has no chevron.
fn header<V: ItemsView>(
    done: &Item,
    fold: Option<(bool, String)>,
    cx: &mut Context<V>,
) -> AnyElement {
    let Item::Done {
        duration_ms,
        cost_usd,
        usage,
        ..
    } = done
    else {
        return div().into_any_element();
    };
    let theme = cx.theme();
    let (muted, fg, border) = (theme.muted_foreground, theme.foreground, theme.border);
    let secs = *duration_ms as f64 / 1000.;
    let label = divider_text("Worked for", secs, None, 0.);
    let full = divider_text("Worked for", secs, *usage, *cost_usd);
    let meta: Vec<String> = full
        .strip_prefix(&label)
        .map(|m| m.trim_start_matches(" · "))
        .unwrap_or_default()
        .split(" · ")
        .filter(|m| !m.is_empty())
        .map(str::to_owned)
        .collect();
    let ring = theme.ring;
    let toggle = match fold {
        // A disclosure button: a Tab stop with a ring, its name and open state for a screen reader (#209).
        Some((open, key)) => {
            let id = SharedString::from(key.clone());
            let row = ui::Pressable::new(id.clone())
                .role(gpui::accesskit::Role::Button)
                .accessibility_label(label.clone())
                .aria_expanded(open)
                .debug_selector(|| "turn-fold".into())
                .on_any_mouse_down(|_, window, _| window.prevent_default())
                .flex_shrink_0()
                .gap_1()
                .px_1()
                .rounded(ui::RADIUS_MD)
                .border_1()
                .border_color(gpui::transparent_black())
                .keyboard_ring(move |s| s.border_color(ring))
                .text_size(ui::BODY)
                .text_color(muted)
                .cursor_pointer()
                .hover(move |s| s.text_color(fg))
                .child(label)
                .child(
                    Icon::new(if open {
                        SkyeIcon::ChevronDown
                    } else {
                        SkyeIcon::ChevronRight
                    })
                    .size_3p5(),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&key, cx)));
            ui::focus_scroll::track_button(id, row).into_any_element()
        }
        None => h_flex()
            .id(SharedString::from(format!("turn-head-{label}")))
            .flex_shrink_0()
            .gap_1()
            .px_1()
            .text_size(ui::BODY)
            .text_color(muted)
            .child(label)
            .into_any_element(),
    };
    h_flex()
        .w_full()
        .justify_center()
        .px_6()
        .child(
            h_flex()
                .w_full()
                .max_w(ui::CHAT_MAX_W)
                .pt_2()
                .pb_1()
                .mb_1()
                .gap_2()
                .border_b_1()
                .border_color(border.opacity(0.6))
                .child(toggle)
                // One line: an item that doesn't fit wraps out of sight whole, the last first (#188).
                .when(!meta.is_empty(), |d| {
                    d.child(
                        div()
                            .debug_selector(|| "turn-meta".into())
                            .flex()
                            .flex_wrap()
                            .flex_1()
                            .min_w_0()
                            .h(META_LINE)
                            .line_height(META_LINE)
                            .overflow_hidden()
                            .text_size(ui::META)
                            .text_color(muted.opacity(0.75))
                            // Holds the first line, so the first item too wraps out of sight when it can't fit.
                            .child(div().w_0().h(META_LINE))
                            .children(meta.into_iter().enumerate().map(|(ix, m)| {
                                div()
                                    .debug_selector(move || format!("turn-meta-{ix}"))
                                    .flex_shrink_0()
                                    .when(ix > 0, |d| d.ml_1())
                                    .child(if ix == 0 { m } else { format!("· {m}") })
                            })),
                    )
                }),
        )
        .into_any_element()
}
