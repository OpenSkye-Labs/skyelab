//! Acceptance (#36): a command list's rows (the palette, its "New thread in…" and "Add project" pages, the file
//! picker) are controls a screen reader can press, not static text. AccessKit on macOS maps `ListBoxOption` to
//! AXStaticText, so each row is a menu item named by its label (#106: an item role, so macOS reports it selected
//! while highlighted; a Button's selection never reached it).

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
        let items = ["Open file", "New thread", "Add project"].map(|l| {
            CommandItem::new(l).child(move |_, _| div().h(px(20.)).child(l))
        });
        div().w(px(400.)).child(
            CommandList::new(&self.state)
                .max_h(px(200.))
                .on_confirm(|_, _, _| {})
                .group(CommandGroup::new().items(items)),
        )
    }
}

#[gpui::test]
fn rows_are_named_buttons_and_the_highlighted_one_is_selected(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let (_host, vcx) = cx.add_window_view(|_, cx| Host {
        state: cx.new(|_| CommandListState::new()),
    });
    vcx.run_until_parked();
    let mut rows: Vec<(String, Option<bool>)> = vcx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.path().iter().any(|e| format!("{e:?}").contains("command-row")))
        .filter(|s| s.path().last().is_some_and(|e| format!("{e:?}").contains("command-row")))
        .map(|s| {
            assert_eq!(s.role(), Some(Role::MenuItem), "row {:?} is not a menu item", s.label());
            (s.label().unwrap_or_default().to_owned(), s.selected())
        })
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        vec![
            ("Add project".to_owned(), Some(false)),
            ("New thread".to_owned(), Some(false)),
            ("Open file".to_owned(), Some(true)),
        ]
    );
}
