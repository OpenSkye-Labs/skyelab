//! One pick per gesture and per shown set of rows: a double-click's second click and a held Enter's repeats pick
//! nothing, even after the first pick showed new rows (Add project's account page would bind the folder).

use super::{CommandItem, CommandList, CommandListState, TextField, TextInput};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, KeyDownEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};
use crate::test_support::snapshots;

struct Host {
    state: Entity<CommandListState>,
    field: Entity<TextInput>,
    rows: Vec<&'static str>,
    ran: Vec<&'static str>,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let this = cx.entity().downgrade();
        let items = self
            .rows
            .iter()
            .map(|&r| CommandItem::new(r).child(move |_, _| div().h(px(20.)).child(r)));
        let list = CommandList::new(&self.state)
            .header(TextField::new(&self.field).into_any_element())
            .items(items)
            .on_confirm(move |ix, _, cx| {
                _ = this.update(cx, |h, cx| {
                    let row = h.rows[ix.row];
                    h.ran.push(row);
                    if row == "Add folder" {
                        h.rows = vec!["Bind to work", "Leave unbound"];
                        cx.notify();
                    }
                });
            });
        div().w(px(400.)).child(list)
    }
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    rows: Vec<&'static str>,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    super::button_test::setup(cx);
    let (host, vcx) = cx.add_window_view(|window, cx| Host {
        state: cx.new(|_| CommandListState::new()),
        field: cx.new(|cx| TextInput::new(window, cx)),
        rows,
        ran: Vec::new(),
    });
    vcx.run_until_parked();
    let field = host.read_with(vcx, |h, _| h.field.clone());
    vcx.update(|window, cx| field.update(cx, |f, cx| f.focus(window, cx)));
    vcx.run_until_parked();
    (host, vcx)
}

fn ran(host: &Entity<Host>, vcx: &mut VisualTestContext) -> Vec<&'static str> {
    host.read_with(vcx, |h, _| h.ran.clone())
}

fn enter(vcx: &mut VisualTestContext, is_held: bool) {
    let keystroke = Keystroke::parse("enter").expect("a key");
    vcx.simulate_event(KeyDownEvent {
        keystroke,
        is_held,
        prefer_character_input: false,
    });
    vcx.run_until_parked();
}

#[gpui::test]
fn a_double_click_picks_once(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec!["Add folder"]);
    let all = vcx.update(|window, _| snapshots(window));
    let row = all.iter().find(|s| s.label() == Some("Add folder"));
    let position = row.expect("row drawn").bounds().center();
    vcx.simulate_mouse_move(position, None, Modifiers::none());
    for click_count in 1..=2 {
        let (button, modifiers, first_mouse) = (MouseButton::Left, Modifiers::none(), false);
        vcx.simulate_event(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count,
            first_mouse,
        });
        vcx.simulate_event(MouseUpEvent {
            button,
            position,
            modifiers,
            click_count,
        });
        vcx.run_until_parked();
    }
    assert_eq!(ran(&host, vcx), ["Add folder"], "DOUBLE_PICK");
}

#[gpui::test]
fn a_held_enter_picks_once(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec!["Add folder"]);
    enter(vcx, false);
    enter(vcx, true);
    enter(vcx, true);
    assert_eq!(ran(&host, vcx), ["Add folder"], "DOUBLE_PICK");
    enter(vcx, false);
    assert_eq!(
        ran(&host, vcx),
        ["Add folder", "Bind to work"],
        "a fresh press on the new rows picks"
    );
}

#[gpui::test]
fn one_pick_per_shown_rows(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec!["stay"]);
    enter(vcx, false);
    enter(vcx, false);
    assert_eq!(ran(&host, vcx), ["stay"], "SECOND_PICK_ON_THE_SAME_ROWS");
    host.update(vcx, |h, cx| {
        h.rows = vec!["stay", "more"];
        cx.notify();
    });
    vcx.run_until_parked();
    enter(vcx, false);
    assert_eq!(
        ran(&host, vcx),
        ["stay", "stay"],
        "new rows take a pick again"
    );
}

/// `select_none`: no row is highlighted, so Enter picks nothing until ↓ highlights the first row (#80).
#[gpui::test]
fn select_none_leaves_enter_with_nothing_to_pick(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec!["Bind to work", "Bind to home"]);
    let state = host.read_with(vcx, |h, _| h.state.clone());
    state.update(vcx, |s, cx| s.select_none(cx));
    vcx.run_until_parked();
    assert_eq!(state.read_with(vcx, |s, _| s.selected()), None);
    enter(vcx, false);
    assert!(ran(&host, vcx).is_empty(), "Enter with nothing highlighted picks nothing");
    vcx.simulate_keystrokes("down");
    vcx.run_until_parked();
    enter(vcx, false);
    assert_eq!(ran(&host, vcx), vec!["Bind to work"]);
}
