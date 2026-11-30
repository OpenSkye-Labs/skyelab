//! Review finding C4: texts that leave the window with no press (a keyboard thread switch replaces the timeline)
//! leave the selection: the old kit clears it when an endpoint's participant departs, so Cmd-C copies nothing gone.

use super::selection_rig::{at, column, copy, drag, ours, ours_selected, window};
use gpui::{ClipboardItem, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

#[gpui::test]
fn texts_that_leave_the_window_leave_the_copy(cx: &mut TestAppContext) {
    let first = Rc::new(Cell::new(true));
    let shown = first.clone();
    let vcx = window(cx, move |_, _| {
        if shown.get() {
            column(vec![ours("a", "Alpha reply text"), ours("b", "Beta reply text")])
        } else {
            column(vec![ours("c", "Gamma other thread")])
        }
    });
    let (from, to) = (at(vcx, "a", 0.0, 0.5), at(vcx, "b", 0.98, 0.5));
    drag(vcx, from, to);
    assert!(copy(vcx).contains("Alpha"), "the drag selected both texts");
    first.set(false);
    vcx.update(|window, cx| {
        window.refresh();
        cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
    });
    vcx.run_until_parked();
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
    let selected = ours_selected(vcx);
    let copied = copy(vcx);
    assert!(
        !selected.contains("Alpha") && !copied.contains("Alpha") && !copied.contains("Beta"),
        "copied text that left the window: selected {selected:?}, copied {copied:?}"
    );
}
