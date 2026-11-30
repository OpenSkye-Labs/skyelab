//! #106: a dock tab is one accessible node. The kit's `TabList` tab is the named, pressable `Tab`; the panel's title
//! inside it adds no node of its own (it was a `Button` named like the tab, so each tab read twice).

use gpui::{Element as _, EntityId, IntoElement as _};

#[test]
fn a_panel_title_adds_no_node_inside_its_tab() {
    let title = super::tab_context_menu::tab_title(EntityId::from(7u64).into(), "Changes");
    assert_eq!(title.into_element().a11y_role(), None, "DUPLICATE_TAB_NODE");
}
