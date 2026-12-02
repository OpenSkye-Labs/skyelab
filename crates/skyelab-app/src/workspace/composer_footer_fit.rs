//! Which of the footer's chips keep their label. A label cut to "All…", "Lo…" or "● …" says nothing (#175, #184), so
//! a chip that can't show its whole label (a long machine name: up to the chip's cap) shows only its icon, and the
//! account shows its dot alone where its name can't keep `MIN_SHOWN` letters, with the full text in the tooltip and
//! the accessible name. Room goes out in the footer's order (#178): the account,
//! then the git state, then the machine, then the checkout. The chips' widths are measured in render; the row's comes
//! from the last frame, so the view redraws only when the choice changes (docs/gpui/fitting.md).

use gpui::{App, Pixels, px};
use std::cell::Cell;

/// The footer row's padding (`px_2`, each side), its gap between items (`gap_x_2`), and the checkout slot's floor.
const PAD: Pixels = px(16.);
const GAP: Pixels = px(8.);
pub(in crate::workspace) const CHECKOUT_FLOOR: Pixels = px(48.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Labels {
    pub account: bool,
    pub machine: bool,
    pub checkout: bool,
}

/// Each part's width laid out alone: whole, and (for the chips) with the icon only.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::workspace) struct Widths {
    pub account: Pixels,
    /// The account's readable form (its name's first letters) and its dot alone.
    pub account_min: Pixels,
    pub dot: Pixels,
    pub end_min: Pixels,
    pub end_max: Pixels,
    pub machine: Option<(Pixels, Pixels)>,
    pub checkout: (Pixels, Pixels),
}

#[derive(Default)]
pub(in crate::workspace) struct FooterRoom {
    row: Cell<Pixels>,
    widths: Cell<Widths>,
    shown: Cell<Option<Labels>>,
}

fn choose(row: Pixels, w: Widths) -> Labels {
    if row <= Pixels::ZERO {
        return Labels {
            account: true,
            machine: true,
            checkout: true,
        };
    }
    let (items, dividers) = if w.machine.is_some() {
        (6., 2.)
    } else {
        (4., 1.)
    };
    let mut room = row - PAD - GAP * (items - 1.) - px(dividers);
    // The account keeps a readable name if everything else at its narrowest leaves room for it; else its dot.
    let others = w.end_min + w.machine.map_or(Pixels::ZERO, |(_, icon)| icon) + w.checkout.1;
    let account = room - others >= w.account_min;
    room -= if account {
        w.account.min(room - others)
    } else {
        w.dot
    };
    room -= w.end_max.min(room).max(w.end_min);
    // The checkout gives way first, then the machine (#211: the old floor let the two swap as the row narrowed).
    let machine = w
        .machine
        .is_some_and(|(whole, _)| room >= whole + w.checkout.1);
    if let Some((whole, icon)) = w.machine {
        room -= if machine { whole } else { icon };
    }
    Labels {
        account,
        machine,
        checkout: (machine || w.machine.is_none()) && room >= w.checkout.0,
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
mod tests {
    use super::*;

    fn widths() -> Widths {
        Widths {
            account: px(100.),
            account_min: px(60.),
            dot: px(6.),
            end_min: px(120.),
            end_max: px(180.),
            machine: Some((px(150.), px(42.))),
            checkout: (px(110.), px(30.)),
        }
    }

    #[test]
    fn the_account_keeps_a_readable_name_or_shows_its_dot() {
        // Chrome 58, end 120, machine icon 42, checkout icon 30: 250 before the account.
        let readable = choose(px(250. + 60.), widths());
        assert!(readable.account, "room for six letters: the name stays");
        let dot = choose(px(250. + 59.), widths());
        assert!(
            !dot.account,
            "less than six letters' room: the dot alone, never a stub (#184)"
        );
        assert!(
            !dot.machine && !dot.checkout,
            "the chips went to their icons first"
        );
    }

    #[test]
    fn the_checkout_gives_way_first_then_the_machine() {
        // 16 + 5 gaps (40) + 2 dividers = 58 of chrome; account 100 and end 180 leave row - 338.
        let wide = choose(px(338. + 150. + 110.), widths());
        assert_eq!(
            wide,
            Labels {
                account: true,
                machine: true,
                checkout: true
            }
        );
        let mid = choose(px(338. + 150. + 60.), widths());
        assert_eq!(
            mid,
            Labels {
                account: true,
                machine: true,
                checkout: false
            }
        );
        let narrow = choose(px(338. + 42. + 110.), widths());
        assert_eq!(
            narrow,
            Labels {
                account: true,
                machine: false,
                checkout: false
            },
            "no room for the machine's label: the checkout's went before it (#211)"
        );
        let tight = choose(px(338. + 60.), widths());
        assert_eq!(
            tight,
            Labels {
                account: true,
                machine: false,
                checkout: false
            }
        );
    }
}
