//! Which of the footer's chips keep their place. A label cut to "All…" or "Lo…" says nothing (#175, #184), and a bare
//! icon says little more (#252), so a low-priority chip (the machine, a draft's checkout menu) that can't show its whole
//! label moves into the footer's "…" menu, as T3's composer moves its controls into "More composer controls". The
//! account is the only place a window shows it (#69), so it always keeps at least `MIN_SHOWN` letters of its name,
//! whatever the width. Room goes out in the footer's order (#178): the account (whole, against the context meter's short
//! form, #236), then the meter's word and the git state, then a draft's checkout menu, then the machine (#287: the
//! Local/New worktree choice stays beside the branch while it can still be made, as T3's does), then the permissions
//! chip's name (#310; Full access always shows its name). The chips' widths are
//! measured in render; the row's comes from the last frame, so the view redraws only when the choice changes
//! (docs/gpui/fitting.md).

use gpui::{App, Pixels, px};
use std::cell::Cell;

/// The footer row's padding (`px_2`, each side) and its gap between items (`gap_x_2`).
const PAD: Pixels = px(16.);
const GAP: Pixels = px(8.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Labels {
    /// The machine chip in the strip, with its name; else in the "…" menu.
    pub machine: bool,
    /// A draft's checkout menu in the strip, with its label; else in the "…" menu.
    pub checkout: bool,
    /// The context meter with its word ("12% context"), else its short form ("12%").
    pub meter: bool,
    /// The "…" menu is drawn: some chip moved into it.
    pub more: bool,
    /// The permissions chip draws its mode's name, else its icon alone (Full access always says so: its name is in
    /// the end's widths, and `perms_label` is zero).
    pub perms: bool,
}

/// Each part's width laid out alone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::workspace) struct Widths {
    pub account: Pixels,
    /// The account's readable form: its name's first letters.
    pub account_min: Pixels,
    pub end_min: Pixels,
    /// `end_min` with the meter's short form (equal to it without a meter).
    pub end_short: Pixels,
    pub end_max: Pixels,
    /// The machine chip with its name (capped). `None` without a machine name, and in a side chat, which runs on its
    /// thread's machine (#260).
    pub machine: Option<Pixels>,
    /// Before the first send, the checkout menu with its label.
    pub checkout_menu: Option<Pixels>,
    /// After the first send, the checkout's one word, always drawn (#261). `None` in a side chat (#236).
    pub checkout_word: Option<Pixels>,
    /// The "…" button.
    pub more: Pixels,
    /// What the permissions chip's name adds to the end's widths (measured with its icon alone): the last label
    /// to get room (#310).
    pub perms_label: Pixels,
}

#[derive(Default)]
pub(in crate::workspace) struct FooterRoom {
    row: Cell<Pixels>,
    widths: Cell<Widths>,
    shown: Cell<Option<Labels>>,
}

/// A chip's room in the row: itself, its divider and the gaps around both.
fn chip(w: Pixels) -> Pixels {
    w + GAP * 2. + px(1.)
}

fn choose(row: Pixels, w: Widths) -> Labels {
    if row <= Pixels::ZERO {
        return Labels {
            machine: true,
            checkout: true,
            meter: true,
            more: false,
            perms: true,
        };
    }
    // The account and the end, one gap apart; the checkout's word after a send is always there.
    let mut room = row - PAD - GAP - w.checkout_word.map_or(Pixels::ZERO, chip);
    // The "…" holds its room whenever a chip may move into it.
    let more = match w.machine.is_some() || w.checkout_menu.is_some() {
        true => w.more + GAP,
        false => Pixels::ZERO,
    };
    // The account takes its room first: everything else at its narrowest (the meter short, the chips in the "…"),
    // then at least its readable name.
    room -= w.account.min(room - w.end_short - more).max(w.account_min);
    let meter = w.end_short >= w.end_min || room >= w.end_min + more;
    let (end_min, end_max) = match meter {
        true => (w.end_min, w.end_max),
        false => (w.end_short, w.end_max - (w.end_min - w.end_short)),
    };
    room -= end_max.min(room - more).max(end_min);
    // One order, kept (#211): the machine gives way first, then a draft's checkout menu (#287). The menu stays only
    // with room for the machine beside it or the "…" the machine then moves into.
    let machine_room = w.machine.map_or(Pixels::ZERO, |m| chip(m).min(more));
    // Both come after the meter's word, or a wider row would give the word the chips' room and hide it.
    let checkout = meter
        && w.checkout_menu
            .is_some_and(|c| room >= chip(c) + machine_room);
    if let Some(c) = w.checkout_menu.filter(|_| checkout) {
        room -= chip(c);
    }
    let machine = meter
        && (checkout || w.checkout_menu.is_none())
        && w.machine.is_some_and(|m| room >= chip(m));
    let more = (w.machine.is_some() && !machine) || (w.checkout_menu.is_some() && !checkout);
    // What is left after everything above, for the permissions chip's name.
    room -= w.machine.filter(|_| machine).map_or(Pixels::ZERO, chip);
    room -= if more { w.more + GAP } else { Pixels::ZERO };
    Labels {
        machine,
        checkout,
        meter,
        more,
        perms: room >= w.perms_label,
    }
}

impl FooterRoom {
    /// The labels this frame draws, from the last frame's row width and these widths.
    pub(in crate::workspace) fn labels(&self, widths: Widths) -> Labels {
        self.widths.set(widths);
        let labels = choose(self.row.get(), widths);
        self.shown.set(Some(labels));
        labels
    }

    /// Stores the row's width; redraws `view` when the choice it makes differs from the one drawn.
    pub(in crate::workspace) fn measured(&self, row: Pixels, view: gpui::EntityId, cx: &mut App) {
        self.row.set(row);
        let now = choose(row, self.widths.get());
        if self.shown.get().is_some_and(|shown| shown != now) {
            // Deferred: a notify sent mid-draw (from prepaint) can be lost (docs/gpui/fitting.md).
            cx.defer(move |cx| cx.notify(view));
        }
    }
}

#[cfg(test)]
#[path = "composer_footer_order_test.rs"]
mod order_test;

#[cfg(test)]
#[path = "composer_footer_meter_order_test.rs"]
mod meter_order_test;

#[cfg(test)]
mod tests {
    use super::*;

    fn widths() -> Widths {
        Widths {
            account: px(100.),
            account_min: px(60.),
            end_min: px(120.),
            end_short: px(120.),
            end_max: px(180.),
            machine: Some(px(150.)),
            checkout_menu: Some(px(110.)),
            checkout_word: None,
            more: px(24.),
            perms_label: px(0.),
        }
    }

    #[test]
    fn the_machine_and_checkout_move_into_the_overflow_before_the_account_is_cut() {
        // Chrome 16 + 8, end 120, "…" 24 + 8: 176 before the account; its readable form is 60.
        let tight = choose(px(176. + 99.), widths());
        assert_eq!(
            tight,
            Labels {
                machine: false,
                checkout: false,
                meter: true,
                more: true,
                perms: true,
            },
            "the chips went into the \"…\" first"
        );
        let tiny = choose(px(200.), widths());
        assert!(!tiny.machine && !tiny.checkout && tiny.more, "{tiny:?}");
    }

    #[test]
    fn the_machine_gives_way_first_then_the_checkout() {
        // 24 of chrome, account 100, end 180: 304, then each chip with its divider takes 17 more.
        let wide = choose(px(304. + 167. + 127.), widths());
        assert_eq!(
            wide,
            Labels {
                machine: true,
                checkout: true,
                meter: true,
                more: false,
                perms: true,
            }
        );
        // #287: room for the checkout menu and the "…" but not the machine: the menu stays beside the branch.
        let mid = choose(px(304. + 127. + 32.), widths());
        assert_eq!(
            mid,
            Labels {
                machine: false,
                checkout: true,
                meter: true,
                more: true,
                perms: true,
            }
        );
        let narrow = choose(px(304. + 127. + 31.), widths());
        assert_eq!(
            narrow,
            Labels {
                machine: false,
                checkout: false,
                meter: true,
                more: true,
                perms: true,
            },
            "no room for the checkout and the \"…\": both went into it (#211: one order)"
        );
        // After a send there is no menu: the machine alone decides.
        let sent = Widths {
            checkout_menu: None,
            ..widths()
        };
        assert!(choose(px(304. + 167.), sent).machine);
        assert!(!choose(px(304. + 166.), sent).machine);
    }

    #[test]
    fn nothing_overflows_without_a_movable_chip() {
        // A side chat: no machine, no checkout; nothing holds room for a "…".
        let w = Widths {
            machine: None,
            checkout_menu: None,
            ..widths()
        };
        assert!(!choose(px(250.), w).more);
    }

    #[test]
    fn the_meter_shortens_before_the_account_is_cut() {
        // #236: a docked side chat. Account 90 whole, 60 readable; meter 80 whole, 30 short; no machine.
        let w = Widths {
            account: px(90.),
            account_min: px(60.),
            end_min: px(80.),
            end_short: px(30.),
            end_max: px(80.),
            machine: None,
            checkout_menu: None,
            checkout_word: None,
            more: px(24.),
            perms_label: px(0.),
        };
        // Chrome 16 + 1 gap (8) = 24. The whole account and the short meter fit; the whole meter not.
        let row = px(24. + 90. + 30. + 20.);
        let labels = choose(row, w);
        assert!(
            !labels.meter,
            "the meter's word gives way before the account: {labels:?}"
        );
        assert!(
            choose(px(24. + 90. + 80.), w).meter,
            "with room, the meter keeps its word"
        );
    }
}
