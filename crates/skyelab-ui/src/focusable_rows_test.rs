//! A focused control in a `list` row keeps its focus once the row scrolls wholly out of view, and a splice keeps the
//! handles of the rows it replaces by themselves.
use super::FocusableRows;
use crate::{Button, test_support};
use gpui::{
    AnyView, AppContext as _, Context, InteractiveElement as _, IntoElement, ListAlignment,
    ListOffset, ListState, ParentElement as _, Render, Styled as _, TestAppContext, Window, div,
    list, px,
};

struct Page {
    list: ListState,
    rows: FocusableRows,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows.clone();
        div().size_full().child(
            list(self.list.clone(), move |i, _, _| {
                let row = div().h(px(40.)).child(
                    Button::new(("b", i))
                        .label(format!("Button {i}"))
                        .debug_selector(move || format!("b{i}")),
                );
                match rows.handle(i) {
                    Some(h) => div().track_focus(&h).child(row).into_any_element(),
                    None => row.into_any_element(),
                }
            })
            .h(px(200.))
            .w(px(300.)),
        )
    }
}

#[gpui::test]
fn a_focused_button_stays_focused_and_drawn_when_its_row_scrolls_away(cx: &mut TestAppContext) {
    test_support::setup(cx);
    let state = ListState::new(0, ListAlignment::Top, px(100.));
    let rows = FocusableRows::default();
    cx.update(|cx| rows.reset(&state, 30, cx));
    let (s, r) = (state.clone(), rows.clone());
    let (_root, vcx) = cx.add_window_view(move |window, cx| {
        let page = cx.new(|_| Page { list: s, rows: r });
        crate::window_root(AnyView::from(page), window, cx)
    });
    vcx.update(|window, _| window.activate_window());
    vcx.run_until_parked();
    vcx.simulate_keystrokes("tab");
    vcx.run_until_parked();
    assert_eq!(vcx.update(|w, cx| rows.focused_row(w, cx)), Some(0));
    state.scroll_to(ListOffset {
        item_ix: 20,
        offset_in_item: px(0.),
    });
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
    assert_eq!(
        vcx.update(|w, cx| rows.focused_row(w, cx)),
        Some(0),
        "the focus left the row scrolled away"
    );
    let focused = vcx.update(|w, cx| w.focused(cx).is_some_and(|f| f.is_rendered(w)));
    assert!(focused, "the focused button isn't drawn any more");
}

#[gpui::test]
fn a_splice_keeps_the_handles_of_rows_replaced_by_themselves(cx: &mut TestAppContext) {
    let state = ListState::new(0, ListAlignment::Top, px(100.));
    let rows = FocusableRows::default();
    cx.update(|cx| {
        rows.reset(&state, 5, cx);
        let before: Vec<_> = (0..5).map(|i| rows.handle(i).expect("a handle")).collect();
        // Rows 1..3 become three rows: the first two keep theirs, the third is new; rows after them shift by one.
        rows.splice(&state, 1..3, 3, cx);
        assert_eq!(state.item_count(), 6);
        assert_eq!(rows.handle(1), Some(before[1].clone()));
        assert_eq!(rows.handle(2), Some(before[2].clone()));
        assert!(!before.contains(&rows.handle(3).expect("a handle")));
        assert_eq!(rows.handle(4), Some(before[3].clone()));
        assert_eq!(rows.handle(5), Some(before[4].clone()));
        // Two rows merged into one keep the first's handle.
        rows.splice(&state, 4..6, 1, cx);
        assert_eq!(state.item_count(), 5);
        assert_eq!(rows.handle(4), Some(before[3].clone()));
        assert_eq!(rows.handle(5), None);
    });
}
