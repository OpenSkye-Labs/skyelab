//! #211.2: the footer's chips give way in one order as the row narrows (since #287 the machine's label first, then a
//! draft's checkout menu). The old rule's two conditions differed by 48 px, so a little less room swapped
//! "my-long-machine-name" for "Local checkout" mid-turn ("1 changed" → "2 changed"). Since #252 a chip that gives way
//! moves into the "…" menu.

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
        // The band where only one of the two fits: the checkout's chip (plus the "…") but not both.
        let room = row - px(304.);
        hit_band |= room >= px(127.) && room < px(207. + 32.);
        assert!(
            !(l.machine && !l.checkout),
            "at {w} px the machine keeps its label while the checkout menu lost its: {l:?}"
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
