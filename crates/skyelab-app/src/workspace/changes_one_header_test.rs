//! #260 item 1: the Changes tab has one header row. The scope picker (and Rewind on a turn) sit on the left, the view
//! toggles and Refresh on the right; no second row holds the picker alone, and the folder's name isn't repeated once
//! the picker shows. Every control stays inside the panel at its narrow width.

use super::changes_model::Scope;
use super::changes_stack_fit_test::{changes_window, resize};
use crate::ui::test_support::snapshots;
use gpui::{Bounds, Pixels};

fn bounds_of(cx: &mut gpui::VisualTestContext, label: &str) -> Option<Bounds<Pixels>> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.visible() && s.label() == Some(label))
        .map(|s| s.bounds())
}

fn row_has_id(cx: &mut gpui::VisualTestContext, id: &'static str) -> bool {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .any(|s| s.path().last() == Some(&gpui::ElementId::Name(id.into())))
}

#[gpui::test]
fn the_scope_picker_shares_the_header_row(cx: &mut gpui::TestAppContext) {
    for w in [560., 288.] {
        let (_dir, view, cx) = changes_window(&["src/a.rs"], w, cx);
        view.update(cx, |v, cx| {
            v.scope = Scope::Turn(3);
            cx.notify();
        });
        resize(cx, w);
        let picker = bounds_of(cx, "Scope: Turn 3").expect("the scope picker is drawn");
        let refresh = bounds_of(cx, "Refresh changes").expect("Refresh is drawn");
        let rewind = bounds_of(cx, "Rewind to before turn 3…").expect("Rewind is drawn");
        for (name, b) in [("picker", picker), ("rewind", rewind)] {
            assert!(
                (b.center().y - refresh.center().y).abs() < gpui::px(2.),
                "TWO_ROWS at {w}: the {name} ({b:?}) isn't on Refresh's row ({refresh:?})"
            );
        }
        assert!(picker.right() <= rewind.left() && rewind.right() <= refresh.left(), "ORDER at {w}");
        assert!(refresh.right() <= gpui::px(w), "CUT at {w}: Refresh past the panel ({refresh:?})");
        assert!(!row_has_id(cx, "change-scopes"), "TWO_ROWS at {w}: the picker's own row is still drawn");
        let folder = super::shown_text::shown_at("changes-folder");
        assert!(folder.is_empty(), "FOLDER at {w}: the folder name repeats beside the picker: {folder:?}");
    }
}
