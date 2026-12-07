//! The sidebar's rows: a flat list's thread row (title, reply preview, meta line) and the plain row (remote projects
//! and their threads).

use super::sidebar::{Ask, RowAccount, RowMarks, SidebarItem, SidebarSection, SnoozeMenu};
use super::sidebar_a11y::{shelf_name, thread_label};
use super::sidebar_badges::{group_badge, scheduled_badge};
use super::sidebar_meta::{
    MetaWidth, ROW_META, account_named, account_readable, branch_icon_width, meta_floors,
    readable_width, row_meta_width, shares_line,
};
use super::sidebar_snooze::hover_actions;
use super::*;
use crate::ui::SkyeIcon;
use crate::ui::color::mix_oklab;
use crate::workspace::dispatch;
use gpui::AnyElement;
use skyelab_core::snooze;

#[path = "sidebar_plain_row.rs"]
mod plain;
use plain::plain_row;

#[cfg(test)]
#[path = "sidebar_spinner_test.rs"]
mod spinner_tests;

fn working(status: ui::Status) -> bool {
    matches!(status, ui::Status::Starting | ui::Status::Running)
}

/// A status badge's glyph: Working's turns (`ui::Spinner`, which repaints only itself), the others stand still.
fn status_icon(icon: SkyeIcon, color: gpui::Hsla, working: bool) -> AnyElement {
    if working {
        ui::Spinner::new()
            .icon(icon)
            .size(gpui::rems(0.75))
            .color(color)
            .into_any_element()
    } else {
        Icon::new(icon)
            .size_3()
            .text_color(color)
            .into_any_element()
    }
}

pub(super) fn section_button(s: &SidebarSection) -> Option<Button> {
    s.button.as_ref().map(|(label, action)| {
        let action = action.boxed_clone();
        Button::new(SharedString::from(format!("section-{}", s.title)))
            .ghost()
            .xsmall()
            .icon(SkyeIcon::Plus)
            .label(label.clone())
            .on_click(move |_, window, cx| dispatch(action.boxed_clone(), window, cx))
    })
}

/// How the list draws rows now: with hover cards or not, and whether a search is on (rows show the matched line).
#[derive(Clone)]
pub(super) struct RowLook {
    pub cards: bool,
    pub searching: bool,
    /// The sidebar clock's now (ms): times and timers are drawn against it.
    pub now: i64,
    /// The meta line's width last frame, which decides whether the account keeps its name (#184).
    pub meta: MetaWidth,
    /// The row's focus handle (`sidebar_keys`), a Tab stop when it is the current row.
    pub focus: Option<gpui::FocusHandle>,
}

/// Where a thread's title starts, so it lines up under its project's name (T3's `ps-9`): row padding + monogram + gap.
pub(super) const THREAD_INDENT: f32 = 36.;

pub(super) fn sidebar_row(
    item: &SidebarItem,
    marks: Option<&RowMarks>,
    indent: bool,
    look: RowLook,
    snooze: &SnoozeMenu,
    window: &gpui::Window,
    cx: &gpui::App,
) -> AnyElement {
    let theme = cx.theme();
    let RowLook {
        cards,
        searching,
        now,
        meta,
        focus,
    } = look;
    let row = if item.project.is_some() {
        thread_row(item, marks, searching, snooze, (now, &meta), window, cx)
    } else {
        plain_row(item, marks, indent, now, theme)
    };
    let row = crate::workspace::thread::composer::draggable_thread(row, &item.id, &item.label);
    let card = marks.and_then(|m| m.card.clone());
    let Some(menu) = marks.filter(|m| has_menu(m)) else {
        let row = super::sidebar::focusable(row, focus, window, theme.ring);
        return super::sidebar_card::with_card(&item.id, row, card, cards);
    };
    let entries: Vec<(SharedString, Box<dyn Action>)> = menu
        .menu
        .iter()
        .map(|(l, a)| (l.clone(), a.boxed_clone()))
        .collect();
    // The sidebar draws the menu above its list: a context menu inside a list row opens but never paints.
    let (sidebar, shelf) = (snooze.sidebar.clone(), menu.shelf.clone());
    let delete = menu.delete.as_ref().map(|a| a.boxed_clone());
    let row = row.on_mouse_down(gpui::MouseButton::Right, move |e, window, cx| {
        cx.stop_propagation();
        let entries = entries
            .iter()
            .map(|(l, a)| (l.clone(), a.boxed_clone()))
            .collect();
        let shelf = shelf.clone();
        let delete = delete.as_ref().map(|a| a.boxed_clone());
        let _ = sidebar.update(cx, |s, cx| {
            s.open_row_menu(entries, shelf, delete, e.position, window, cx)
        });
    });
    let row = super::sidebar::focusable(row, focus, window, theme.ring);
    super::sidebar_card::with_card(&item.id, row, card, cards)
}

/// Whether a right press on the row opens a menu.
fn has_menu(marks: &RowMarks) -> bool {
    !marks.menu.is_empty() || marks.shelf.is_some()
}

/// A flat list's thread row, after T3's three lines: project and time; title; machine, account, PR, branch, logo.
/// While searching, the matched line (or the last reply) sits under the title.
fn thread_row(
    item: &SidebarItem,
    marks: Option<&RowMarks>,
    searching: bool,
    snooze: &SnoozeMenu,
    (now, meta): (i64, &MetaWidth),
    window: &gpui::Window,
    cx: &gpui::App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let action = item.action.boxed_clone();
    let empty = RowMarks::default();
    let marks = marks.unwrap_or(&empty);
    let (pinned, unread) = (marks.pinned, marks.unread);
    let project = item.project.clone().unwrap_or_default();
    let snoozed = marks.shelf.as_ref().and_then(|s| s.snoozed_until);
    let running = item.status.is_some_and(working);
    let status = if let Some(ask) = marks.ask {
        // T3's colors: amber for a permission, indigo for a question, violet for a plan.
        let (icon, color) = match ask {
            Ask::Approval => (SkyeIcon::TriangleAlert, theme.warning),
            Ask::Input => (
                SkyeIcon::MessageCircle,
                mix_oklab(theme.blue, theme.magenta, 0.7),
            ),
            Ask::Plan => (
                SkyeIcon::ClipboardList,
                mix_oklab(theme.magenta, theme.blue, 0.6),
            ),
        };
        Some((icon, ask.label().into(), color, false))
    } else if let Some(until) = snoozed.filter(|_| !running) {
        // T3's alarm clock: asleep shows when it wakes; woke (passed, not opened yet) says so.
        if snooze::is_woke(Some(until), now) {
            Some((SkyeIcon::AlarmClock, "Woke".into(), theme.warning, false))
        } else {
            let when = snooze::wake_label(until, now).into();
            Some((SkyeIcon::AlarmClock, when, theme.info, false))
        }
    } else if let Some((icon, word)) = item.status.and_then(ui::Status::badge) {
        let color = item
            .status
            .map_or(theme.muted_foreground, |s| s.color(theme));
        // T3's working timer: how long the turn has run.
        let word: SharedString = match marks.started_ms {
            Some(at) => format!("{word} {}", ui::elapsed(now - at)).into(),
            None => word.into(),
        };
        Some((icon, word, color, running))
    } else {
        // T3's "Done": a finished turn nobody has looked at yet.
        unread.then_some((SkyeIcon::CircleCheck, "Done".into(), theme.success, false))
    };
    // What line 1 gives the right side: the state with its icon, else the time.
    let right_w = match &status {
        Some((_, word, ..)) => gpui::px(12. + 4.) + super::sidebar_meta::meta_width(word, window),
        None => item.updated_ms.map_or(gpui::px(0.), |t| {
            super::sidebar_meta::meta_width(&ui::ago(now, t), window)
        }),
    };
    let right = match status {
        Some((icon, word, color, spin)) => h_flex()
            .flex_shrink_0()
            .gap_1()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(ui::ink(theme, color))
            .child(status_icon(icon, color, spin))
            .child(word)
            .into_any_element(),
        // Moved on without a reload by the sidebar's clock (`sidebar_clock.rs`).
        None => div()
            .flex_shrink_0()
            .text_color(theme.muted_foreground)
            .children(item.updated_ms.map(|t| ui::ago(now, t)))
            .into_any_element(),
    };
    let account = match &item.account {
        _ if marks.same_account => None,
        // Without the provider: the meta line is narrow, and the label names the login.
        Some(RowAccount::Bound(acc)) => Some(
            ui::AccountBadge::new(acc.id.clone(), acc.label.clone())
                .text_size(ROW_META)
                .muted(),
        ),
        Some(RowAccount::Unbound) => Some(ui::AccountBadge::unbound().text_size(ROW_META)), // a warning: not muted
        Some(RowAccount::Hidden) | None => None,
    };
    // The machine it runs on: a linked machine's, else this one (T3's environment line).
    let machine = marks
        .machine
        .clone()
        .unwrap_or_else(crate::workspace::env_picker::EnvPicker::this_machine);
    // The account keeps a readable name where it fits beside the others at their floors, else its dot alone (#184);
    // the hover card and accessible name keep the whole name.
    let line = meta.get(marks.nested);
    let others = meta_floors(item, marks, window);
    let readable = account
        .as_ref()
        .map(|b| account_readable(&b.name(), window));
    let named = readable.is_none_or(|r| account_named(line, others, r));
    let account_w = readable.map_or(gpui::px(0.), |r| if named { r } else { gpui::px(6.) });
    // The machine keeps a readable name after the account, else its icon alone (the stub rule).
    let machine_named = account_named(line, others + account_w, readable_width(&machine, window));
    // Line 1's project the same way (beside the time, state or hover buttons), else its monogram; each after a gap_1p5.
    // The hover buttons take room whenever they are drawn: on hover, or while their menu stays open.
    let shelf_id = marks.shelf.as_ref().map(|s| s.id);
    let hovered = shelf_id.is_some() && snooze.hovered == shelf_id;
    let menu_open = marks
        .shelf
        .as_ref()
        .is_some_and(|s| snooze.open.as_ref().is_some_and(|o| o.0 == s.id));
    let hover_w = if hovered || menu_open {
        gpui::px(56.)
    } else {
        gpui::px(0.)
    };
    let badges_w = super::sidebar_badges::badges_width(
        pinned,
        marks.group.map(|g| g.0),
        marks.scheduled,
        window,
    );
    let line1 = gpui::px(16. + 6. * 3.) + right_w.max(hover_w) + badges_w;
    let project_named = account_named(line, line1, readable_width(&project, window));
    let account = account.map(|b| b.dot_only(!named));
    let muted = theme.muted_foreground;
    let selector = format!("row-{}", item.id);
    let group = SharedString::from(format!("hover-{}", item.id));
    let actions = marks
        .shelf
        .clone()
        .map(|s| hover_actions(s, &shelf_name(item, marks, &project), snooze, now, theme));
    // On hover (or with its menu open) the buttons take the status's place in the layout, so the title gives them
    // room and ends in "…" (#104); drawn over it, they cut its letters with no ellipsis.
    let right = h_flex().text_size(ui::META).map(|el| match actions {
        Some(a) if hovered || menu_open => {
            let fill = if item.selected {
                theme.sidebar_accent
            } else {
                theme.sidebar_accent.opacity(0.7)
            };
            el.child(a.pl_1().rounded(ui::RADIUS_MD).bg(fill))
        }
        // Not hovered: still in the accessibility tree (pressable by name), drawn nowhere and taking no room.
        Some(a) => el
            .relative()
            .child(right)
            .child(div().absolute().right_0().top_0().invisible().child(a)),
        None => el.child(right),
    });
    let track_hover = shelf_id.map(|id| {
        let sidebar = snooze.sidebar.clone();
        move |on: &bool, _: &mut gpui::Window, cx: &mut gpui::App| {
            let on = *on;
            let _ = sidebar.update(cx, |s, cx| {
                let next = if on {
                    Some(id)
                } else {
                    s.snooze.hovered.filter(|h| *h != id)
                };
                if s.snooze.hovered != next {
                    s.snooze.hovered = next;
                    cx.notify();
                }
            });
        }
    });
    let a11y_label = thread_label(item, &project, marks, unread);
    let provider = match &item.account {
        Some(RowAccount::Bound(acc)) => Some(acc.provider),
        _ => None,
    };
    ui::row_surface(v_flex(), item.id.clone(), item.selected, theme)
        .aria_label(a11y_label)
        // macOS: AXShowMenu opens the row menu (skyelab_ax_sys::patch_nodes), as on Files rows (#157); offered only
        // when the row has the menu `sidebar_row` opens on a right press.
        .accessibility_id(format!(
            "{}thread-row-{}",
            if has_menu(marks) {
                ui::MENU_ID_PREFIX
            } else {
                ""
            },
            item.id
        ))
        .group(group.clone())
        .debug_selector(move || selector.clone())
        // In px: rem steps follow the text size (docs/gpui/lists.md). Rows sit about 100 px apart, as T3's.
        .py(gpui::px(13.))
        .gap(gpui::px(5.))
        .when(marks.nested, |this| this.pl(gpui::px(26.))) // under its group's row, inside the list
        .font_weight(gpui::FontWeight::NORMAL)
        .on_click(move |_, window, cx| dispatch(action.boxed_clone(), window, cx))
        .when_some(track_hover, |row, f| row.on_hover(f))
        // Line 1: the project (not under a group's row, nor when all rows share it), the pin and badges, then the time or the state.
        .child(
            h_flex()
                .h(gpui::px(16.))
                .min_w_0()
                .gap_1p5()
                .text_size(ROW_META)
                .text_color(muted)
                .when(marks.shows_project(&project), |el| {
                    el.child(ui::Monogram::new(&project))
                        .when(project_named, |el| {
                            el.child(
                                crate::workspace::shown_text::label(
                                    format!("row-project:{}", item.id),
                                    project.clone(),
                                )
                                .min_w_0()
                                .text_ellipsis(),
                            )
                        })
                })
                .when(pinned, |this| {
                    this.child(Icon::new(SkyeIcon::Pin).size_3().flex_shrink_0())
                })
                .children(
                    marks
                        .group
                        .map(|(count, open, group)| group_badge(count, open, group, theme)),
                )
                .when(marks.scheduled, |this| this.child(scheduled_badge()))
                .child(div().flex_1())
                .child(right),
        )
        // Line 2: the title, brighter and larger than the lines around it.
        .child(
            div()
                .debug_selector({
                    let id = item.id.clone();
                    move || format!("row-title:{id}")
                })
                .h(gpui::px(20.))
                .min_w_0()
                .truncate()
                .text_color(theme.sidebar_foreground)
                .when(unread, |d| d.font_weight(gpui::FontWeight::MEDIUM))
                .when(item.selected, |d| d.font_weight(gpui::FontWeight::SEMIBOLD))
                .child(item.label.clone()),
        )
        .children(
            marks
                .preview
                .clone()
                .filter(|_| searching)
                .map(|(p, words)| super::sidebar_preview::preview(p, words, muted, theme)),
        )
        // Line 3: the machine and the account, then the pull request, the branch and the provider's logo.
        .child(
            h_flex()
                .h(gpui::px(16.))
                .min_w_0()
                .gap_1()
                .relative()
                .children(meta.recorder(marks.nested, snooze.sidebar.clone()))
                .text_size(ROW_META)
                .text_color(muted)
                .child({
                    let w = row_meta_width(&machine, window);
                    let floor = readable_width(&machine, window);
                    h_flex()
                        .flex_shrink_0()
                        .when(machine_named, |el| {
                            shares_line(el, branch_icon_width(window) + gpui::px(2.), w, 2., floor)
                        })
                        .gap_1()
                        .child(Icon::new(SkyeIcon::Monitor).size_3().flex_shrink_0())
                        .when(machine_named, |el| {
                            el.child(
                                crate::workspace::shown_text::label(
                                    format!("row-machine:{}", item.id),
                                    machine,
                                )
                                .min_w_0()
                                .text_ellipsis(),
                            )
                        })
                })
                .children(account.map(|badge| {
                    let floor = readable.filter(|_| named).unwrap_or(gpui::px(6.));
                    div()
                        .map(|d| super::sidebar_meta::gives_way(d, floor))
                        .max_w(gpui::px(112.))
                        .ml_1()
                        .truncate()
                        .child(badge)
                }))
                .child(div().flex_1())
                .children(marks.pr.as_ref().map(|pr| {
                    use crate::workspace::pr_watch::{checks_look, state_look};
                    let (icon, color, _) = state_look(pr.state, theme);
                    // Checks only matter while the PR can still merge.
                    let checks = checks_look(pr.checks, theme)
                        .filter(|_| !pr.state.is_some_and(skyelab_git::PrState::is_done));
                    h_flex()
                        .flex_shrink_0()
                        .gap_0p5()
                        .text_color(color)
                        .child(Icon::new(icon).size_3())
                        .child(pr.label.clone())
                        .children(checks.map(|(icon, color, _)| {
                            Icon::new(icon).size_3().ml_0p5().text_color(color)
                        }))
                }))
                .children(marks.branch.clone().map(|b| {
                    // Branches that share a prefix (`feature/…`) differ after their last `/`: the row shows
                    // that part, cut at its start when even it doesn't fit (#104). The row's hover card and
                    // its accessible name have the whole branch.
                    let end = b
                        .rsplit_once('/')
                        .map_or(b.as_ref(), |(_, end)| end)
                        .to_owned();
                    let w = row_meta_width(&end, window);
                    h_flex()
                        .map(|el| shares_line(el, branch_icon_width(window), w, 4., gpui::px(56.)))
                        .gap_0p5()
                        .child(Icon::new(SkyeIcon::GitBranch).size_3().flex_shrink_0())
                        .child(
                            crate::workspace::shown_text::label(
                                format!("row-branch:{}", item.id),
                                end,
                            )
                            .min_w_0()
                            .text_ellipsis_start(),
                        )
                }))
                // The provider runs the account; the hover card and the accessible name name the account.
                .children(provider.map(|p| ui::provider_logo(p, gpui::px(12.), cx))),
        )
}
