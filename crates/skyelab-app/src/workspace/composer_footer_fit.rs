//! Which of the footer's machine and checkout chips keep their label. A label cut to "All…" or "Lo…" says nothing
//! (#175), so a chip that can't show its whole label (or, for a long machine name, [`MACHINE_TEXT_CAP`] of it) shows
//! only its icon (the machine's goes first), keeping the full text in its tooltip and accessible name. The room is measured as `docs/gpui/fitting.md` says: the row and the
//! parts that never give way, one frame old, with a redraw only when the choice changes.

use gpui::{App, Pixels, SharedString, Window, px};
use std::cell::Cell;
use std::rc::Rc;

/// The footer row's padding (`px_2`, each side) and its gap between items (`gap_x_2`).
const PAD: Pixels = px(16.);
const GAP: Pixels = px(8.);
/// The machine chip without its name (padding, icon, chevron and their gaps) and the gaps around its name.
const MACHINE_CHROME: Pixels = px(48.);
/// The most of a machine name the chip shows (its 160 px cap less its chrome): a longer name is cut there, which
/// still reads as the name; a chip that can't give it this much shows the icon instead.
const MACHINE_TEXT_CAP: Pixels = px(112.);
const MACHINE_ICON_ONLY: Pixels = px(42.);
/// The checkout item without its label (icon and gap). The menu before the first send adds a button's padding and
/// caret.
const CHECKOUT_CHROME: Pixels = px(18.);
const MENU_EXTRA: Pixels = px(32.);

/// Which labels show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Labels {
    pub machine: bool,
    pub checkout: bool,
}

/// What the last frame measured, and what the choice was made from.
#[derive(Default)]
pub(in crate::workspace) struct FooterRoom {
    row: Cell<Pixels>,
    account: Cell<Pixels>,
    right: Cell<Pixels>,
    /// The full labels' widths (`None`: no machine chip), the checkout's extra when it is a menu, and the choice.
    machine_text: Cell<Option<Pixels>>,
    checkout_text: Cell<Pixels>,
    menu: Cell<bool>,
    shown: Cell<Option<Labels>>,
}

impl FooterRoom {
    fn choose(&self) -> Labels {
        let row = self.row.get();
        if row <= Pixels::ZERO {
            return Labels {
                machine: true,
                checkout: true,
            };
        }
        let machine = self.machine_text.get();
        let (items, dividers) = if machine.is_some() {
            (6., 2.)
        } else {
            (4., 1.)
        };
        let room =
            row - PAD - GAP * (items - 1.) - px(dividers) - self.account.get() - self.right.get();
        let extra = if self.menu.get() {
            MENU_EXTRA
        } else {
            Pixels::ZERO
        };
        let checkout = self.checkout_text.get() + CHECKOUT_CHROME + extra;
        let Some(m) = machine else {
            return Labels {
                machine: false,
                checkout: room >= checkout,
            };
        };
        Labels {
            machine: room >= m + MACHINE_CHROME + checkout,
            checkout: room >= MACHINE_ICON_ONLY + checkout,
        }
    }

    /// The labels this frame draws, from the last frame's room and these labels' widths.
    pub(in crate::workspace) fn labels(
        self: &Rc<Self>,
        machine: Option<&SharedString>,
        checkout: &str,
        menu: bool,
        window: &Window,
    ) -> Labels {
        let width = |text: &str| {
            let style = window.text_style();
            let run = style.to_run(text.len());
            let size = crate::ui::META.to_pixels(window.rem_size());
            window
                .text_system()
                .shape_line(text.to_owned().into(), size, &[run], None)
                .width
                + px(1.)
        };
        self.machine_text
            .set(machine.map(|m| width(m).min(MACHINE_TEXT_CAP)));
        self.checkout_text.set(width(checkout));
        self.menu.set(menu);
        let labels = self.choose();
        self.shown.set(Some(labels));
        labels
    }

    /// Stores one measured part; redraws `view` when the choice it makes differs from the one drawn.
    pub(in crate::workspace) fn measured(
        self: &Rc<Self>,
        part: Part,
        width: Pixels,
        view: gpui::EntityId,
        cx: &mut App,
    ) {
        let cell = match part {
            Part::Row => &self.row,
            Part::Account => &self.account,
            Part::Right => &self.right,
        };
        cell.set(width);
        if self.shown.get().is_some_and(|shown| shown != self.choose()) {
            // Deferred: a notify sent mid-draw (from prepaint) can be lost (docs/gpui/fitting.md).
            cx.defer(move |cx| cx.notify(view));
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::workspace) enum Part {
    Row,
    Account,
    Right,
}
