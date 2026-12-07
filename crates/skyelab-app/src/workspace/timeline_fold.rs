//! A turn's fold: a finished turn's "Worked for 4m 20s ›" header, a running turn's live row, and the capped box an
//! opened fold shows its rows in. The rules (which rows fold, where the header goes) are shared with the phone in
//! `skyelab_agent::timeline::fold`.

use super::thread_items::{ItemsView, render_row};
use super::thread_model::Item;
use super::timeline_text::divider_text;
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{AnyElement, Context, ScrollHandle, SharedString, Window, div, prelude::*, px};
use skyelab_agent::DeltaKind;
pub(super) use skyelab_agent::timeline::fold::{
    Fold, files_key, fold_head, fold_key_of, fold_of, folded_rows, head, live_latest, reply_of,
    rows_of, turn_start,
};
#[cfg(test)]
pub(super) use skyelab_agent::timeline::fold::{fold_key, folded_by};

/// The tallest an opened fold's box grows before it scrolls (T3's 18rem).
pub(super) const FOLD_BOX_MAX: gpui::Pixels = px(288.);

/// Row `ix` as its turn's fold shows it: nothing while a fold hides it, the fold's header (and its opened box) on the
/// first row it hides, as drawn by `render_row` otherwise. A finished turn with nothing to fold still gets its
/// "Worked for …" line above its reply, so every turn reads the same way (its divider row then draws nothing).
pub(super) fn fold_row<V: ItemsView>(
    this: &mut V,
    ix: usize,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    let items = this.items();
    let Some(fold) = fold_of(items, ix, this.live_turn()) else {
        let plain = reply_of(items, ix)
            .filter(|&done| fold_head(items, done).is_none())
            .map(|done| header(&items[done], None, cx));
        // Find's marks go on rows drawn here; a folded row is marked where its box draws it.
        let row = render_row(this, ix, window, cx);
        let row = super::find_marks::mark_row(this, ix, row, cx);
        return match plain {
            Some(head) => v_flex().w_full().child(head).child(row).into_any_element(),
            None => row,
        };
    };
    if head(items, fold) != Some(ix) {
        return v_flex().w_full().into_any_element();
    }
    let key = fold_key_of(items, fold);
    let open = this.is_expanded(&key);
    let header = match fold {
        Fold::Done(done) => header(&items[done], Some((open, key.clone())), cx),
        Fold::Live => live_row(this, open, key.clone(), cx),
    };
    let body = open.then(|| fold_box(this, fold, window, cx));
    v_flex()
        .w_full()
        .child(header)
        .children(body)
        .into_any_element()
}

/// An opened fold's rows in one box that scrolls past [`FOLD_BOX_MAX`], with fades where rows hide (T3's work log). A
/// running turn's box keeps its newest row in view while the reader is at its bottom.
// shortcut: draws every row of the fold each frame while it is open; virtualize the box if very long turns get slow.
fn fold_box<V: ItemsView>(
    this: &mut V,
    fold: Fold,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    // By the fold's first row, which the live row and the finished line share: a box the reader followed keeps its
    // place when the turn ends.
    let rows = folded_rows(this.items(), fold);
    let keys: Vec<u64> = rows.iter().map(|&j| this.items().key(j)).collect();
    let id = SharedString::from(format!("fold-box-{}", keys.first().copied().unwrap_or(0)));
    let scroll = window
        .use_keyed_state(id.clone(), cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone();
    // Find's match in this box comes into view; else a running turn's box follows its newest row from its end.
    let at_end = scroll.offset().y <= -scroll.max_offset().y + px(1.);
    match this.take_box_reveal(&keys) {
        Some(k) => scroll.scroll_to_top_of_item(keys.iter().position(|&x| x == k).unwrap_or(0)),
        None if fold == Fold::Live && at_end => scroll.scroll_to_bottom(),
        None => {}
    }
    let rows: Vec<AnyElement> = rows
        .into_iter()
        .map(|j| {
            let row = render_row(this, j, window, cx);
            super::find_marks::mark_row(this, j, row, cx)
        })
        .collect();
    let bg = cx.theme().background;
    let (top, bottom, check) = ui::edge_fade::vertical_fades(&scroll, bg, window);
    div()
        .relative()
        .w_full()
        .child(
            v_flex()
                .id(id)
                .debug_selector(|| "fold-box".into())
                .w_full()
                .max_h(FOLD_BOX_MAX)
                .overflow_y_scroll()
                .a11y_scroll_area()
                .track_scroll(&scroll)
                .children(rows),
        )
        .children(top.map(|d| d.debug_selector(|| "fold-box-fade-top".into())))
        .children(bottom.map(|d| d.debug_selector(|| "fold-box-fade-bottom".into())))
        .child(check)
        .into_any_element()
}

/// What the live row says: the newest row its turn hides.
pub(super) fn live_label<V: ItemsView>(this: &V) -> String {
    let items = this.items();
    let Some(item) = live_latest(items).and_then(|j| items.get(j)) else {
        return "Working".into();
    };
    let first_line = |t: &str| {
        t.lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .to_owned()
    };
    match item {
        Item::Tool(t) => {
            let home = dirs::home_dir();
            let what = super::tool_cards::tool_summary(t, this.files_root(), home.as_deref());
            format!("{} {}", t.name, first_line(&what))
                .trim()
                .to_owned()
        }
        Item::Thinking { .. }
        | Item::Live {
            kind: DeltaKind::Thinking,
            ..
        } => "Thinking".into(),
        Item::Subagent(s) => format!("{} {}", s.kind, s.description).trim().to_owned(),
        Item::Todo(_) => "Updated the todo list".into(),
        Item::Output { .. } => "Output".into(),
        Item::Text(t) => first_line(t),
        _ => "Working".into(),
    }
}

/// T3's live work row: the running turn's newest work in one line, its icon breathing, a disclosure that opens the
/// turn's rows in the capped box. One line tall whatever it names, so the list under it never jumps.
fn live_row<V: ItemsView>(this: &V, open: bool, key: String, cx: &mut Context<V>) -> AnyElement {
    let label = skyelab_core::hidden_text::reveal(&live_label(this)).into_owned();
    let theme = cx.theme();
    let (muted, fg, ring) = (theme.muted_foreground, theme.foreground, theme.ring);
    let id = SharedString::from(key.clone());
    let row = ui::Pressable::new(id.clone())
        .role(gpui::accesskit::Role::Button)
        .accessibility_label(label.clone())
        .aria_expanded(open)
        .debug_selector(|| "live-work".into())
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .min_w_0()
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
        .child(Icon::new(SkyeIcon::Sparkles).size_3p5().pulse())
        .child(div().min_w_0().truncate().child(label))
        .child(
            Icon::new(if open {
                SkyeIcon::ChevronDown
            } else {
                SkyeIcon::ChevronRight
            })
            .size_3p5(),
        )
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&key, cx)));
    let row = ui::focus_scroll::track_button(id, row).into_any_element();
    // The finished turn's line box (`header`), its rule not drawn yet: the line that replaces this one at the turn's
    // end is just as tall, so nothing under it moves.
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
                .border_color(gpui::transparent_black())
                .child(row)
                .child(div().w_0().h(META_LINE)),
        )
        .into_any_element()
}

/// Whether the finished turn ending at row `done` drew its "Worked for …" line above a row: above its folded work,
/// or above its reply. Its divider row then shows only the turn's changed files.
pub(super) fn headed(items: &super::thread_model::Items, done: usize) -> bool {
    fold_head(items, done).is_some()
        || (turn_start(items, done)..done).any(|j| reply_of(items, j) == Some(done))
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
        is_error,
        duration_ms,
        cost_usd,
        usage,
        error,
        ..
    } = done
    else {
        return div().into_any_element();
    };
    let theme = cx.theme();
    // A failed or stopped turn folds too; its line says how it ended, a failure in the danger color.
    let verb = skyelab_agent::timeline::cards::done_verb(*is_error, error.as_deref());
    let (fg, border) = (theme.foreground, theme.border);
    let muted = if verb == "Failed after" {
        ui::ink(theme, theme.danger)
    } else {
        theme.muted_foreground
    };
    let secs = *duration_ms as f64 / 1000.;
    let label = divider_text(verb, secs, None, 0.);
    let full = divider_text(verb, secs, *usage, *cost_usd);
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
