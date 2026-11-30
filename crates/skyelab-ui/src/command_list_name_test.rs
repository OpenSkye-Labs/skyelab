//! #106: a command list is named by its caller ("Commands" in the palette), and its highlighted row is reported
//! selected where macOS can see it. AccessKit's macOS bridge reports selection only on item-like roles (a Button's
//! `selected` never reaches VoiceOver), and maps `ListBoxOption` to static text (#36), so rows are menu items:
//! named, pressable and selectable.

use super::{CommandGroup, CommandItem, CommandList, CommandListState};
use crate::test_support::snapshots;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Role, Styled as _,
    TestAppContext, Window, div, px,
};

struct Host {
    state: Entity<CommandListState>,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let items = ["Open file", "New thread", "Add project"]
            .map(|l| CommandItem::new(l).child(move |_, _| div().h(px(20.)).child(l)));
        div().w(px(400.)).child(
            CommandList::new(&self.state)
                .accessibility_label("Commands")
                .max_h(px(200.))
                .on_confirm(|_, _, _| {})
                .group(CommandGroup::new().items(items)),
        )
    }
}

#[gpui::test]
fn the_list_is_named_and_its_highlighted_row_is_a_selected_item(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let (_host, vcx) = cx.add_window_view(|_, cx| Host {
        state: cx.new(|_| CommandListState::new()),
    });
    vcx.run_until_parked();
    let nodes = vcx.update(|window, _| snapshots(window));
    let list = nodes
        .iter()
        .find(|s| s.role() == Some(Role::ListBox))
        .expect("the list");
    assert_eq!(list.label(), Some("Commands"), "UNNAMED_LIST");
    let rows: Vec<_> = nodes
        .iter()
        .filter(|s| s.path().last().is_some_and(|e| format!("{e:?}").contains("command-row")))
        .collect();
    assert_eq!(rows.len(), 3);
    for r in &rows {
        assert_eq!(r.role(), Some(Role::MenuItem), "ROW_ROLE: {:?}", r.label());
    }
    let selected: Vec<_> = rows.iter().filter(|r| r.selected() == Some(true)).collect();
    assert_eq!(selected.len(), 1, "ONE_SELECTED");
    assert_eq!(selected[0].label(), Some("Open file"), "SELECTED_IS_HIGHLIGHTED");
}
