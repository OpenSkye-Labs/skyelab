//! Issue #121 (.agent/plans/2026-11-30-palette-design.md), criteria 1 and 2: the command list takes T3's measures at
//! our 14 px rem (list padding 8, rows 8/6, one-line 32 and two-line 48 tall, headers 28 with 6 more above a later
//! one) and fades an edge that has more to scroll instead of cutting a row there.

use super::{CommandGroup, CommandItem, CommandList, CommandListState, CommandRow, SkyeIcon};
use super::{TextField, TextInput};
use crate::test_support::snapshots;
use gpui::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
    Role, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

struct Host {
    state: Entity<CommandListState>,
    field: Entity<TextInput>,
    /// Each group: its heading and its rows (label, with a second line).
    groups: Vec<(&'static str, Vec<(String, bool)>)>,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let mut list = CommandList::new(&self.state)
            .max_h(px(300.))
            .header(TextField::new(&self.field).into_any_element());
        for (label, rows) in &self.groups {
            let items = rows.iter().map(|(name, two)| {
                let (name, two) = (name.clone(), *two);
                CommandItem::new(name.clone()).child(move |_, _| {
                    CommandRow::new(SkyeIcon::File, name.clone())
                        .subtitle(two.then(|| "src/alpha".into()))
                })
            });
            list = list.group(CommandGroup::new().label(*label).items(items));
        }
        div().w(px(576.)).child(list)
    }
}

fn window<'a>(
    cx: &'a mut TestAppContext,
    groups: Vec<(&'static str, Vec<(String, bool)>)>,
) -> &'a mut VisualTestContext {
    super::button_test::setup(cx);
    let (host, vcx) = cx.add_window_view(move |window, cx| Host {
        state: cx.new(|_| CommandListState::new()),
        field: cx.new(|cx| TextInput::new(window, cx)),
        groups,
    });
    vcx.run_until_parked();
    let field = host.read_with(vcx, |h, _| h.field.clone());
    vcx.update(|window, cx| field.update(cx, |f, cx| f.focus(window, cx)));
    vcx.run_until_parked();
    vcx
}

fn list_bounds(vcx: &mut VisualTestContext) -> Bounds<Pixels> {
    vcx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.role() == Some(Role::ListBox))
        .expect("a listbox")
        .bounds()
}

fn row(vcx: &mut VisualTestContext, label: &str) -> Option<Bounds<Pixels>> {
    vcx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.role() == Some(Role::MenuItem) && s.label() == Some(label) && s.visible())
        .map(|s| s.bounds())
}

fn fades(vcx: &mut VisualTestContext) -> (bool, bool) {
    (
        vcx.debug_bounds("command-list-fade-top").is_some(),
        vcx.debug_bounds("command-list-fade-bottom").is_some(),
    )
}

#[gpui::test]
fn rows_and_headers_take_t3_measures(cx: &mut TestAppContext) {
    let vcx = window(
        cx,
        vec![
            ("Alpha", vec![("one".into(), true), ("two".into(), true)]),
            ("Beta", vec![("three".into(), false)]),
        ],
    );
    let list = list_bounds(vcx);
    let one = row(vcx, "one").expect("row one drawn");
    let two = row(vcx, "two").expect("row two drawn");
    let three = row(vcx, "three").expect("row three drawn");
    // The list pads 8; the first header (6 + 16 + 6) sits on top of the first row.
    assert_eq!(one.left() - list.left(), px(8.), "list side padding");
    assert_eq!(list.right() - one.right(), px(8.), "list side padding");
    assert_eq!(one.top() - list.top(), px(8. + 28.), "padding + header");
    assert_eq!(one.size.height, px(48.), "two-line row: 6 + 20 + 16 + 6");
    assert_eq!(two.top(), one.bottom(), "rows touch");
    // A later header has 6 more above it.
    assert_eq!(three.top() - two.bottom(), px(6. + 28.), "second header");
    assert_eq!(three.size.height, px(32.), "one-line row: 6 + 20 + 6");
    // Everything fits: no fade on either edge.
    assert_eq!(fades(vcx), (false, false));
}

#[gpui::test]
fn a_long_list_fades_the_edges_with_more_to_scroll(cx: &mut TestAppContext) {
    let rows = (0..30).map(|i| (format!("row {i}"), false)).collect();
    let vcx = window(cx, vec![("Alpha", rows)]);
    assert_eq!(fades(vcx), (false, true), "at the top: only the bottom fades");
    let fade = vcx
        .debug_bounds("command-list-fade-bottom")
        .expect("bottom fade");
    assert_eq!(fade.size.height, px(24.), "T3's 1.5rem fade");
    assert_eq!(fade.bottom(), list_bounds(vcx).bottom(), "on the list's edge");

    for _ in 0..12 {
        vcx.simulate_keystrokes("down");
    }
    vcx.run_until_parked();
    assert_eq!(fades(vcx), (true, true), "in the middle: both edges fade");

    // Up from the first row wraps to the last, which scrolls to the end.
    for _ in 0..13 {
        vcx.simulate_keystrokes("up");
    }
    vcx.run_until_parked();
    assert_eq!(fades(vcx), (true, false), "at the end: only the top fades");
    let last = row(vcx, "row 29").expect("last row drawn");
    let list = list_bounds(vcx);
    assert!(
        last.bottom() + px(8.) <= list.bottom() + px(0.01),
        "the last row is whole above the list's bottom padding: {last:?} in {list:?}"
    );
}

#[gpui::test]
fn moving_the_selection_moves_nothing_else(cx: &mut TestAppContext) {
    let rows = (0..4).map(|i| (format!("row {i}"), i % 2 == 0)).collect();
    let vcx = window(cx, vec![("Alpha", rows)]);
    let all = |vcx: &mut VisualTestContext| {
        (0..4)
            .map(|i| row(vcx, &format!("row {i}")).expect("row drawn"))
            .collect::<Vec<_>>()
    };
    let before = (all(vcx), list_bounds(vcx));
    vcx.simulate_keystrokes("down");
    vcx.run_until_parked();
    assert_eq!((all(vcx), list_bounds(vcx)), before, "a key move shifts no row");
    let third = row(vcx, "row 2").expect("row drawn").center();
    vcx.simulate_mouse_move(third, None, gpui::Modifiers::none());
    vcx.run_until_parked();
    assert_eq!((all(vcx), list_bounds(vcx)), before, "a hover shifts no row");
}

#[gpui::test]
fn wrapping_down_to_the_first_row_scrolls_back_to_the_top(cx: &mut TestAppContext) {
    let rows = (0..30).map(|i| (format!("row {i}"), false)).collect();
    let vcx = window(cx, vec![("Alpha", rows)]);
    vcx.simulate_keystrokes("up"); // wraps to the last row: scrolled to the end
    vcx.run_until_parked();
    vcx.simulate_keystrokes("down"); // wraps to the first row
    vcx.run_until_parked();
    assert_eq!(fades(vcx), (false, true), "back at the top: only the bottom fades");
    assert!(
        vcx.debug_bounds("command-heading").is_some(),
        "the heading above the first row shows again"
    );
}

#[gpui::test]
fn a_key_reveals_a_row_above_the_scroll_top_clear_of_the_fade(cx: &mut TestAppContext) {
    let rows = (0..30).map(|i| (format!("row {i}"), false)).collect();
    let vcx = window(cx, vec![("Alpha", rows)]);
    // Row 0 is selected; the wheel takes the view to the end, so the rows near it are above the scroll top.
    let list = list_bounds(vcx);
    vcx.simulate_event(gpui::ScrollEvent {
        // In the list's side padding, on no row: a pointer resting on a row would select it.
        position: gpui::point(list.left() + px(3.), list.center().y),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-2000.))),
        ..Default::default()
    });
    vcx.run_until_parked();
    assert!(row(vcx, "row 3").is_none(), "precondition: scrolled past the first rows");
    vcx.simulate_keystrokes("down down down"); // row 3, above the scroll top
    vcx.run_until_parked();
    let b = row(vcx, "row 3").expect("revealed");
    let list = list_bounds(vcx);
    assert!(
        b.top() >= list.top() + px(24.) - px(0.01),
        "clear of the top fade: {b:?} in {list:?}"
    );
}
