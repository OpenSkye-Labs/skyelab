//! Own UI kit, stage 8g-1, criterion 2: opening a dialog clears a selection on our engine behind it, so Cmd-C in the
//! dialog can't copy what the user selected on the page.

use super::dialog_test::open;
use super::selection_rig::{at, column, copy, drag, ours, ours_selected, window};
use gpui::TestAppContext;

#[gpui::test]
fn opening_a_dialog_clears_our_selection_behind_it(cx: &mut TestAppContext) {
    let vcx = window(cx, |_, _| {
        column(vec![ours("behind", "Text behind the dialog")])
    });
    let (from, to) = (at(vcx, "behind", 0.02, 0.5), at(vcx, "behind", 0.98, 0.5));
    drag(vcx, from, to);
    assert!(
        ours_selected(vcx).contains("behind"),
        "the drag selected the text behind"
    );

    open(vcx, "Rename thread");
    assert!(
        ours_selected(vcx).is_empty(),
        "the dialog cleared our selection"
    );
    assert!(
        !vcx.update(super::selection::has_selection),
        "nothing is selected in either engine"
    );
    let copied = copy(vcx);
    assert!(
        !copied.contains("Text behind"),
        "cmd-c copied text from behind the dialog: {copied:?}"
    );

    // A selection hidden while the dialog is open is still gone once it closes.
    vcx.simulate_keystrokes("escape");
    vcx.run_until_parked();
    assert_eq!(
        ours_selected(vcx),
        "",
        "the selection came back after the dialog closed"
    );
}
