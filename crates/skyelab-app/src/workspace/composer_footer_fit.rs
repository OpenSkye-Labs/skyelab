//! Which of the footer's chips keep their label. A label cut to "All…" or "Lo…" says nothing (#175, #184), so a chip
//! that can't show its whole label (a long machine name: up to the chip's cap) shows only its icon. The account is
//! the only place a window shows it (#69), so it always keeps at least `MIN_SHOWN` letters of its name, whatever the
//! width. Room goes out in the footer's order (#178): the account (whole, against the context meter's short form,
//! #236), then the meter's word and the git state, then the machine, then the checkout. The chips' widths are measured in render; the row's comes
//! from the last frame, so the view redraws only when the choice changes (docs/gpui/fitting.md).

use gpui::{App, Pixels, px};
use std::cell::Cell;

/// The footer row's padding (`px_2`, each side), its gap between items (`gap_x_2`), and the checkout slot's floor.
const PAD: Pixels = px(16.);
const GAP: Pixels = px(8.);
pub(in crate::workspace) const CHECKOUT_FLOOR: Pixels = px(48.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Labels {
    pub machine: bool,
    pub checkout: bool,
    /// The context meter with its word ("12% context"), else its short form ("12%").
    pub meter: bool,
}

/// Each part's width laid out alone: whole, and (for the chips) with the icon only.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::workspace) struct Widths {
    pub account: Pixels,
    /// The account's readable form: its name's first letters.
    pub account_min: Pixels,
    pub end_min: Pixels,
    /// `end_min` with the meter's short form (equal to it without a meter).
    pub end_short: Pixels,
    pub end_max: Pixels,
    pub machine: Option<(Pixels, Pixels)>,
    /// `None` in a side chat, which leaves its thread's checkout to that thread's footer (#236).
    pub checkout: Option<(Pixels, Pixels)>,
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
            machine: true,
            checkout: true,
            meter: true,
        };
    }
    // Each chip but the account comes with a divider; the end has none.
    let chips = f32::from(u8::from(w.machine.is_some()) + u8::from(w.checkout.is_some()));
    let (items, dividers) = (2. + 2. * chips, chips);
    let mut room = row - PAD - GAP * (items - 1.) - px(dividers);
    // The account takes its room first: everything else at its narrowest (the meter short), then at least its
    // readable name.
    let checkout_icon = w.checkout.map_or(Pixels::ZERO, |(_, icon)| icon);
    let icons = w.machine.map_or(Pixels::ZERO, |(_, icon)| icon) + checkout_icon;
    room -= w.account.min(room - w.end_short - icons).max(w.account_min);
    let meter = w.end_short >= w.end_min || room >= w.end_min + icons;
    let (end_min, end_max) = match meter {
        true => (w.end_min, w.end_max),
        false => (w.end_short, w.end_max - (w.end_min - w.end_short)),
    };
    room -= end_max.min(room).max(end_min);
    // The checkout gives way first, then the machine (#211: the old floor let the two swap as the row narrowed).
    let machine = w
        .machine
        .is_some_and(|(whole, _)| room >= whole + checkout_icon);
    if let Some((whole, icon)) = w.machine {
        room -= if machine { whole } else { icon };
    }
    Labels {
        machine,
        checkout: (machine || w.machine.is_none())
            && w.checkout.is_some_and(|(whole, _)| room >= whole),
        meter,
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
            end_min: px(120.),
            end_short: px(120.),
            end_max: px(180.),
            machine: Some((px(150.), px(42.))),
            checkout: Some((px(110.), px(30.))),
        }
    }

    #[test]
    fn the_machine_and_checkout_give_way_before_the_account() {
        // Chrome 58, end 120, machine icon 42, checkout icon 30: 250 before the account; its readable form is 60.
        let tight = choose(px(250. + 59.), widths());
        assert_eq!(
            tight,
            Labels {
                machine: false,
                checkout: false,
                meter: true
            },
            "the chips went to their icons first"
        );
        let tiny = choose(px(200.), widths());
        assert!(!tiny.machine && !tiny.checkout, "{tiny:?}");
    }

    #[test]
    fn the_checkout_gives_way_first_then_the_machine() {
        // 16 + 5 gaps (40) + 2 dividers = 58 of chrome; account 100 and end 180 leave row - 338.
        let wide = choose(px(338. + 150. + 110.), widths());
        assert_eq!(
            wide,
            Labels {
                machine: true,
                checkout: true,
                meter: true
            }
        );
        let mid = choose(px(338. + 150. + 60.), widths());
        assert_eq!(
            mid,
            Labels {
                machine: true,
                checkout: false,
                meter: true
            }
        );
        let narrow = choose(px(338. + 42. + 110.), widths());
        assert_eq!(
            narrow,
            Labels {
                machine: false,
                checkout: false,
                meter: true
            },
            "no room for the machine's label: the checkout's went before it (#211)"
        );
        let tight = choose(px(338. + 60.), widths());
        assert_eq!(
            tight,
            Labels {
                machine: false,
                checkout: false,
                meter: true
            }
        );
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
            checkout: Some((px(110.), px(14.))),
        };
        // Chrome 16 + 3 gaps (24) + 1 divider = 41. The whole account and the short meter fit; the whole meter not.
        let row = px(41. + 90. + 30. + 14. + 20.);
        let labels = choose(row, w);
        assert!(
            !labels.meter,
            "the meter's word gives way before the account: {labels:?}"
        );
        assert!(
            choose(px(41. + 90. + 80. + 14.), w).meter,
            "with room, the meter keeps its word"
        );
    }
}
