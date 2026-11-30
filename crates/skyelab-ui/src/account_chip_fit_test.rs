//! An account chip in a narrow row truncates its name inside the row (#69): only a wrapper that refuses to shrink
//! (the thread header, the status bar) keeps it whole.

use super::AccountBadge;
use gpui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};

struct Host;
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            crate::h_flex()
                .w(px(120.))
                .gap_2()
                .child("Pushes as")
                .child(AccountBadge::new("side", "Claude long-account-name-here").chip()),
        )
    }
}

#[gpui::test]
fn a_chip_in_a_narrow_row_stays_inside_it(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        super::install_theme(cx).expect("every theme file parses");
    });
    let (_, cx) = cx.add_window_view(|_, _| Host);
    cx.run_until_parked();
    let chip = cx.debug_bounds("account-chip").expect("the chip is drawn");
    assert!(
        chip.right() <= px(120.5),
        "CHIP_SPILLS: the chip ends at {:?}, past its 120 px row",
        chip.right()
    );
}
