//! The plain sidebar row: remote projects and their threads.

use super::super::sidebar::{RowAccount, RowMarks, SidebarItem};
use super::super::sidebar_a11y::plain_label;
use super::super::sidebar_badges::scheduled_badge;
use super::{THREAD_INDENT, status_icon, working};
use crate::ui::{self, SkyeIcon};
use crate::ui::{Icon, h_flex};
use crate::workspace::dispatch;
use gpui::div;
use gpui::prelude::*;

pub(super) fn plain_row(
    item: &SidebarItem,
    marks: Option<&RowMarks>,
    indent: bool,
    now: i64,
    theme: &crate::ui::Theme,
) -> gpui::Stateful<gpui::Div> {
    let action = item.action.boxed_clone();
    let is_project = item.account.is_some();
    let (pinned, unread) = marks.map_or((false, false), |m| (m.pinned, m.unread));
    let scheduled = marks.is_some_and(|m| m.scheduled);
    // A project row is never lifted (T3 keeps project headers flat): a selected one is only set in medium weight.
    let a11y_label = plain_label(item);
    ui::row(item.id.clone(), item.selected && !is_project, theme)
        .aria_label(a11y_label)
        .when(item.selected && is_project, |this| {
            this.aria_selected(true)
                .font_weight(gpui::FontWeight::MEDIUM)
        })
        .on_click(move |_, window, cx| dispatch(action.boxed_clone(), window, cx))
        .when(indent, |this| this.pl(gpui::px(THREAD_INDENT)))
        .when(is_project, |this| {
            this.child(ui::Monogram::new(&item.label))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(unread, |d| d.font_weight(gpui::FontWeight::MEDIUM))
                .child(item.label.clone()),
        )
        .when(pinned, |this| {
            this.child(
                Icon::new(SkyeIcon::Pin)
                    .size_3()
                    .text_color(theme.muted_foreground),
            )
        })
        .when(scheduled, |this| this.child(scheduled_badge()))
        // T3's unread dot: a finished turn nobody has looked at yet.
        .when(unread, |this| this.child(ui::StatusDot::new(theme.info)))
        .children(item.account.as_ref().and_then(|a| {
            let badge = match a {
                RowAccount::Bound(acc) => ui::AccountBadge::new(acc.id.clone(), acc.label.clone()),
                RowAccount::Unbound => ui::AccountBadge::unbound(),
                RowAccount::Hidden => return None,
            };
            Some(div().flex_shrink_0().max_w(gpui::px(104.)).child(badge))
        }))
        .children(match item.status.and_then(ui::Status::badge) {
            Some((icon, word)) => {
                let color = item
                    .status
                    .map_or(theme.muted_foreground, |s| s.color(theme));
                Some(
                    h_flex()
                        .flex_shrink_0()
                        .gap_1()
                        .text_size(ui::META)
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(ui::ink(theme, color))
                        .child(status_icon(icon, color, item.status.is_some_and(working)))
                        .child(word)
                        .into_any_element(),
                )
            }
            // shortcut: the time is computed when the sidebar draws, so an idle sidebar shows it as of its last redraw;
            // add a minute timer if stale times get noticed.
            None => item.updated_ms.map(|t| {
                div()
                    .flex_shrink_0()
                    .text_size(ui::META)
                    .font_weight(gpui::FontWeight::NORMAL)
                    .text_color(theme.muted_foreground)
                    .child(ui::ago(now, t))
                    .into_any_element()
            }),
        })
}
