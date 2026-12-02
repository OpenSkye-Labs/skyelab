//! #211.2: the footer's chips give way in one order as the row narrows: the checkout's label first, then the
//! machine's. The machine's label needed its width plus 48 px while the checkout's needed only its own, so a little
//! less room swapped "my-long-machine-name" for "Local checkout" mid-turn ("1 changed" → "2 changed").

use super::*;

fn widths() -> Widths {
    Widths {
        account: px(100.),
        account_min: px(60.),
        dot: px(6.),
        end_min: px(120.),
        end_max: px(180.),
        // A long machine name: wider than the checkout's label, as on the reporter's machine.
        machine: Some((px(190.), px(42.))),
        checkout: (px(110.), px(30.)),
    }
}

fn count(l: Labels) -> u8 {
    u8::from(l.account) + u8::from(l.machine) + u8::from(l.checkout)
}

#[test]
fn labels_only_grow_with_the_row_and_never_swap() {
    let mut last: Option<Labels> = None;
    let mut hit_band = false;
    for w in 300..=900 {
        let row = px(w as f32);
        let l = choose(row, widths());
        // The band the old rule swapped in: the checkout's label fits, the machine's (plus 48) doesn't.
        let room = row - px(338.);
        hit_band |= room >= px(110.) && room < px(190. + 48.);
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
