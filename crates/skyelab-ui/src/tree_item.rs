//! A tree's row for assistive tech (#106): `TreeItem` with its level and, on a folder, its open state. AccessKit's
//! macOS bridge drops both (VoiceOver gets an outline row and nothing more), so the row also says them in its
//! description: "folder, expanded, level 1", "file, level 2". The tree around the rows is a `Role::Tree`.

use gpui::{Div, SharedString, Stateful, StatefulInteractiveElement as _, accesskit::Role};

/// `row` as a tree item named `name` at `level` (1 at the root); `open` is a folder's state, `None` on a file.
pub fn tree_item(
    row: Stateful<Div>,
    name: impl Into<SharedString>,
    level: usize,
    open: Option<bool>,
) -> Stateful<Div> {
    let spoken = match open {
        Some(true) => format!("folder, expanded, level {level}"),
        Some(false) => format!("folder, collapsed, level {level}"),
        None => format!("file, level {level}"),
    };
    let row = row
        .role(Role::TreeItem)
        .aria_label(name)
        .aria_level(level)
        .aria_description(spoken);
    match open {
        Some(open) => row.aria_expanded(open),
        None => row,
    }
}
