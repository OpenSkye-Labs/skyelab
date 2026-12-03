//! #211.2: the footer's chips give way in one order as the row narrows: the checkout's label first, then the
//! machine's. The machine's label needed its width plus 48 px while the checkout's needed only its own, so a little
//! less room swapped "my-long-machine-name" for "Local checkout" mid-turn ("1 changed" → "2 changed"). Since #252 a
//! chip that gives way moves into the "…" menu.

use super::*;

fn widths() -> Widths {
    Widths {
        account: px(100.),
        account_min: px(60.),
        end_min: px(120.),
        end_short: px(120.),
        end_max: px(180.),
        // A long machine name: wider than the checkout's label, as on the reporter's machine.
        machine: Some(px(190.)),
        checkout_menu: Some(px(110.)),
        checkout_word: None,
        more: px(24.),
    }
}

fn count(l: Labels) -> u8 {
    u8::from(l.machine) + u8::from(l.checkout)
}

#[test]
fn labels_only_grow_with_the_row_and_never_swap() {
    let mut last: Option<Labels> = None;
    let mut hit_band = false;
    for w in 300..=900 {
        let row = px(w as f32);
        let l = choose(row, widths());
        // The band the old rule swapped in: the checkout's chip fits, the machine's (plus the "…") doesn't.
        let room = row - px(304.);
        hit_band |= room >= px(127.) && room < px(207. + 32.);
        assert!(
            !(l.checkout && !l.machine),
            "at {w} px the checkout keeps its label while the machine lost its: {l:?}"
        );
        if let Some(prev) = last {
            assert!(
                count(l) >= count(prev)
                    && (!prev.machine || l.machine)
                    && (!prev.checkout || l.checkout),
                "at {w} px a wider row shows fewer labels: {prev:?} → {l:?}"
            );
        }
        last = Some(l);
    }
    assert!(
        hit_band,
        "the sweep reached the width band where the labels swapped"
    );
}
