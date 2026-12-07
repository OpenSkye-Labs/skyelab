//! Review of #252: while the meter is short its spare room fit the machine, and one pixel more gave the meter its
//! word and moved the machine into the "…". The meter's word comes before the machine (the module's order), so a
//! wider row never hides a chip.

use super::*;

#[test]
fn widening_the_row_never_hides_the_machine_for_the_meters_word() {
    let w = Widths {
        account: px(100.),
        account_min: px(60.),
        end_min: px(120.),
        end_short: px(70.),
        end_max: px(120.),
        machine: Some(px(60.)),
        checkout_menu: None,
        checkout_word: None,
        more: px(24.),
        perms_label: px(0.),
    };
    let mut prev = choose(px(200.), w);
    for r in 201..=600 {
        let l = choose(px(r as f32), w);
        assert!(
            !prev.machine || l.machine,
            "NON_MONOTONIC at {r}: {prev:?} -> {l:?}"
        );
        prev = l;
    }
}
