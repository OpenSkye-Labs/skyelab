//! A thread row's settle and snooze hover buttons, and the menus the sidebar draws above its list (snooze, and a
//! row's right-click menu): a popover inside a list row never paints.

use super::sidebar::{RowShelf, Sidebar};
use super::*;
use crate::ui::SkyeIcon;
use skyelab_core::snooze;

/// The open snooze or row menu (its thread, 0 for a project row; where it opened; the menu), and the sidebar that
/// owns it.
#[derive(Clone)]
pub(in crate::workspace) struct SnoozeMenu {
    pub open: Option<(i64, gpui::Point<gpui::Pixels>, Entity<crate::ui::PopupMenu>)>,
    pub sidebar: gpui::WeakEntity<Sidebar>,
    /// The row under the pointer: its Snooze and Settle take the status's place in the layout (#104). Kept here, not
    /// as a `group_hover` style: GPUI applies hover styles only at paint, after layout.
    pub hovered: Option<i64>,
}

impl SnoozeMenu {
    pub(super) fn new(cx: &mut Context<Sidebar>) -> Self {
        Self {
            open: None,
            sidebar: cx.entity().downgrade(),
            hovered: None,
        }
    }

    /// The open menu, above everything at the point it opened.
    pub(super) fn render(&self) -> Option<impl IntoElement + use<>> {
        let (_, at, menu) = self.open.as_ref()?;
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(*at)
                    .snap_to_window_with_margin(gpui::px(8.))
                    .child(div().occlude().child(menu.clone())),
            )
            .with_priority(1),
        )
    }
}

/// How long after a row's shelf button acted the next press is ignored: the rows below slid up, so a second click
/// already on its way would land on another row's button (T3's `MOVED_ROW_PRESS_DELAY_MS`).
const SHELF_PRESS_GUARD: std::time::Duration = std::time::Duration::from_millis(500);

impl Sidebar {
    /// Whether a shelf button press may act now; records it when it may.
    pub(in crate::workspace) fn take_shelf_press(&mut self) -> bool {
        let now = std::time::Instant::now();
        if self
            .shelf_pressed
            .is_some_and(|at| now.duration_since(at) < SHELF_PRESS_GUARD)
        {
            return false;
        }
        self.shelf_pressed = Some(now);
        true
    }

    /// Opens thread `id`'s snooze menu at `at` (window coordinates), in the sidebar's action context so a pick
    /// reaches the workspace whatever held the focus.
    pub(in crate::workspace) fn open_snooze(
        &mut self,
        id: i64,
        host: Option<SharedString>,
        at: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = self.focus.clone();
        let menu = crate::ui::PopupMenu::build(window, cx, move |menu, _, _| {
            super::super::thread_list::snooze_menu(
                menu.action_context(focus.clone()),
                id,
                host.clone(),
            )
        });
        self.show_menu(id, at, menu, window, cx);
    }

    /// A row's right-click menu at `at`: its entries, then (a thread row) settle and snooze, then Delete.
    pub(in crate::workspace) fn open_row_menu(
        &mut self,
        entries: Vec<(SharedString, Box<dyn gpui::Action>)>,
        shelf: Option<RowShelf>,
        delete: Option<Box<dyn gpui::Action>>,
        at: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = self.focus.clone();
        let id = shelf.as_ref().map_or(0, |s| s.id);
        let menu = crate::ui::PopupMenu::build_at(at, window, cx, move |mut menu, window, cx| {
            menu = menu.action_context(focus.clone());
            for (label, action) in &entries {
                menu = menu.menu(label.clone(), action.boxed_clone());
            }
            menu = match &shelf {
                Some(s) => super::super::thread_list::shelf_menu(menu, s, window, cx),
                None => menu,
            };
            match &delete {
                Some(d) => menu.separator().menu_danger("Delete", d.boxed_clone()),
                None => menu,
            }
        });
        self.show_menu(id, at, menu, window, cx);
    }

    fn show_menu(
        &mut self,
        id: i64,
        at: gpui::Point<gpui::Pixels>,
        menu: Entity<crate::ui::PopupMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        menu.focus_handle(cx).focus(window, cx);
        cx.subscribe(&menu, |this, _, _: &gpui::DismissEvent, cx| {
            this.snooze.open = None;
            cx.notify();
        })
        .detach(); // lives as long as the menu, which the next open or a dismiss drops
        self.snooze.open = Some((id, at, menu));
        cx.notify();
    }
}

/// T3's settle and snooze buttons, shown over the status or time while the row is hovered.
pub(super) fn hover_actions(
    s: RowShelf,
    title: &str,
    snooze: &SnoozeMenu,
    now: i64,
    theme: &crate::ui::Theme,
) -> gpui::Stateful<gpui::Div> {
    use super::super::thread_list::{Shelf, ShelveThread};
    let (id, host) = (s.id, s.host.clone());
    let menu_host = host.clone();
    let button = |name: &str, icon: SkyeIcon, tip: &'static str| {
        Button::new(SharedString::from(format!("{name}-{id}")))
            .ghost()
            .xsmall()
            .icon(Icon::new(icon).size_3())
            .tooltip(tip)
            // Every row has these: the thread's title tells them apart.
            .accessibility_label(format!("{tip}: {title}"))
    };
    let guard = snooze.sidebar.clone();
    let act = |to: Shelf| {
        let (host, guard) = (host.clone(), guard.clone());
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            if !guard
                .update(cx, |s, _| s.take_shelf_press())
                .unwrap_or(true)
            {
                return;
            }
            let host = host.clone();
            crate::workspace::dispatch(Box::new(ShelveThread { id, to, host }), window, cx)
        }
    };
    // the old kit's Button lets a click bubble on to the row, which would open the thread too.
    let row = h_flex()
        .id(SharedString::from(format!("shelf-actions-{id}")))
        .gap_0p5()
        .text_color(theme.muted_foreground)
        .on_click(|_, _, cx| cx.stop_propagation());
    if s.settled {
        return row.child(
            button("unsettle", SkyeIcon::Undo2, "Un-settle").on_click(act(Shelf::Unsettle)),
        );
    }
    if snooze::is_asleep(s.snoozed_until, now) {
        return row
            .child(button("wake", SkyeIcon::AlarmClockOff, "Wake now").on_click(act(Shelf::Wake)));
    }
    let sidebar = snooze.sidebar.clone();
    row.child(div().debug_selector(move || format!("snooze-{id}")).child(
        button("snooze", SkyeIcon::AlarmClock, "Snooze").on_click(move |_, window, cx| {
            // Just under the pointer, as a dropdown from the button would sit.
            let at = window.mouse_position() + gpui::point(gpui::px(-8.), gpui::px(12.));
            let host = menu_host.clone();
            let _ = sidebar.update(cx, |s, cx| s.open_snooze(id, host, at, window, cx));
        }),
    ))
    .child(button("settle", SkyeIcon::Check, "Settle").on_click(act(Shelf::Settle)))
}
