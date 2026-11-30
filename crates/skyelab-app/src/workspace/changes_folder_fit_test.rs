//! #104: a short folder name that fits the narrow Changes list is shown whole (it was capped at 80% of its own
//! width, so `scripts` read `sc…s`).

use super::changes_names_fit_test::{narrow_changes, shown_fitting};
use gpui::TestAppContext;

#[gpui::test]
fn a_short_folder_that_fits_is_never_cut(cx: &mut TestAppContext) {
    let (_dir, _view, cx) = narrow_changes(&["scripts/build.sh", "src/main.rs"], cx);
    assert_eq!(shown_fitting(cx, "dir:scripts"), "scripts", "SHORT_FOLDER_CUT");
    assert_eq!(shown_fitting(cx, "dir:src"), "src", "SHORT_FOLDER_CUT");
}
