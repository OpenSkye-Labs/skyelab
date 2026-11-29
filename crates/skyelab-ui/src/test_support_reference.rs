//! The snapshots of ours plus gpui-base's, for tests whose window still draws gpui-base or gpui-component widgets
//! (the parity tests, the a11y audits): together they are the set gpui-base's registry held before 8b. 8j deletes it.

pub use super::ElementSnapshot;
use gpui::{ElementId, Window};

fn theirs(s: &gpui_base::test_support::ElementSnapshot) -> ElementSnapshot {
    // Their `focused()` panics when the binding was missed; their Debug names that case instead.
    // shortcut: reads Debug text, until 8j deletes this bridge.
    let missed = format!("{s:?}").contains("focused: <binding missed>");
    ElementSnapshot {
        role: s.role(),
        path: s.path().to_vec(),
        checked: s.checked(),
        selected: s.selected(),
        expanded: s.expanded(),
        value: s.value().map(|v| v.to_owned().into()),
        bounds: s.bounds(),
        visible: s.visible(),
        focused: if missed { None } else { s.focused() },
        offers_focus: missed,
        disabled: s.disabled(),
        label: s.label().map(|v| v.to_owned().into()),
        description: s.description().map(|v| v.to_owned().into()),
        placeholder: s.placeholder().map(|v| v.to_owned().into()),
    }
}

/// Ours and gpui-base's, in no particular order.
pub fn snapshots(window: &Window) -> Vec<ElementSnapshot> {
    let mut all = super::snapshots(window);
    all.extend(
        gpui_base::test_support::snapshots(window)
            .iter()
            .map(theirs),
    );
    all
}

/// The one element below `scope` whose id is `id`: ours, else gpui-base's own `find` (which reads a declared
/// semantic owner's facts). Panics when more than one matches.
pub fn find(window: &Window, scope: &[ElementId], id: &ElementId) -> Option<ElementSnapshot> {
    let mut ours: Vec<_> = super::snapshots(window)
        .into_iter()
        .filter(|s| {
            s.path.len() > scope.len() && s.path.starts_with(scope) && s.path.last() == Some(id)
        })
        .collect();
    let theirs_match = gpui_base::test_support::find(window, scope, id).map(|s| theirs(&s));
    assert!(
        ours.len() + usize::from(theirs_match.is_some()) <= 1,
        "ambiguous ElementId {id:?}; ours: {:?}",
        ours.iter().map(|s| &s.path).collect::<Vec<_>>()
    );
    ours.pop().or(theirs_match)
}
