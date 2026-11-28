//! Own UI kit, stage 4b (.agent/plans/2026-11-29-own-ui-kit-command-list.md), criteria 2 to 4: our command list's
//! keys, pointer, scrolling, redraws and accessibility, driven by keystrokes and clicks.

use super::{CommandGroup, CommandItem, CommandList, CommandListState, ListIx};
use gpui::{
    AppContext as _, Bounds, Context, Entity, IntoElement, Modifiers, ParentElement as _, Pixels,
    Render, Role, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};
use gpui_base::test_support::{ElementSnapshot, snapshots};
use gpui_component::input::{Input, InputState};
use std::{cell::RefCell, rc::Rc};

type Confirmed = Rc<RefCell<Vec<ListIx>>>;

struct Host {
    state: Entity<CommandListState>,
    field: Entity<InputState>,
    /// Each group: an optional heading and its rows' labels.
    groups: Vec<(Option<&'static str>, Vec<String>)>,
    confirmed: Confirmed,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let (confirmed, state) = (self.confirmed.clone(), self.state.clone());
        let mut list = CommandList::new(&self.state)
            .max_h(px(200.))
            .header(Input::new(&self.field).into_any_element())
            .on_confirm(move |ix, _, cx| {
                // Picking may update the list it came from.
                state.update(cx, |s, cx| s.select(ix, cx));
                confirmed.borrow_mut().push(ix);
            });
        for (label, rows) in &self.groups {
            let items = rows.iter().map(|r| {
                let text = r.clone();
                CommandItem::new(r.clone()).child(move |_, _| div().h(px(20.)).child(text.clone()))
            });
            let group = CommandGroup::new().items(items);
            list = list.group(match label {
                Some(l) => group.label(*l),
                None => group,
            });
        }
        div().w(px(400.)).child(list)
    }
}

fn rows(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix} {i}")).collect()
}

fn window<'a>(
    cx: &'a mut TestAppContext,
    groups: Vec<(Option<&'static str>, Vec<String>)>,
) -> (Entity<Host>, Confirmed, &'a mut VisualTestContext) {
    super::button_test::setup(cx);
    let confirmed = Confirmed::default();
    let log = confirmed.clone();
    let (host, vcx) = cx.add_window_view(move |window, cx| Host {
        state: cx.new(|_| CommandListState::new()),
        field: cx.new(|cx| InputState::new(window, cx)),
        groups,
        confirmed: log,
    });
    vcx.run_until_parked();
    let field = host.read_with(vcx, |h, _| h.field.clone());
    vcx.update(|window, cx| field.update(cx, |f, cx| f.focus(window, cx)));
    vcx.run_until_parked();
    (host, confirmed, vcx)
}

fn tree(vcx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    vcx.update(|window, _| snapshots(window))
}

fn node(vcx: &mut VisualTestContext, label: &str) -> Option<ElementSnapshot> {
    tree(vcx)
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
}

fn list_bounds(vcx: &mut VisualTestContext) -> Bounds<Pixels> {
    tree(vcx)
        .into_iter()
        .find(|s| s.role() == Some(Role::ListBox))
        .expect("a listbox")
        .bounds()
}

fn selected(host: &Entity<Host>, vcx: &mut VisualTestContext) -> Option<ListIx> {
    let state = host.read_with(vcx, |h, _| h.state.clone());
    state.read_with(vcx, |s, _| s.selected())
}

fn keys(vcx: &mut VisualTestContext, keys: &str) {
    vcx.simulate_keystrokes(keys);
    vcx.run_until_parked();
}

fn ix(section: usize, row: usize) -> Option<ListIx> {
    Some(ListIx { section, row })
}

fn two_groups() -> Vec<(Option<&'static str>, Vec<String>)> {
    vec![
        (Some("First"), rows("a", 2)),
        (Some("Second"), rows("b", 2)),
    ]
}

#[gpui::test]
fn keys_move_wrap_and_confirm(cx: &mut TestAppContext) {
    let (host, confirmed, vcx) = window(cx, two_groups());
    assert_eq!(
        selected(&host, vcx),
        ix(0, 0),
        "the first item starts highlighted"
    );
    keys(vcx, "down");
    assert_eq!(selected(&host, vcx), ix(0, 1));
    keys(vcx, "down");
    assert_eq!(
        selected(&host, vcx),
        ix(1, 0),
        "past the heading of the next group"
    );
    keys(vcx, "down down");
    assert_eq!(selected(&host, vcx), ix(0, 0), "wraps at the end");
    keys(vcx, "up");
    assert_eq!(selected(&host, vcx), ix(1, 1), "wraps at the start");
    keys(vcx, "enter");
    assert_eq!(*confirmed.borrow(), vec![ListIx { section: 1, row: 1 }]);
}

#[gpui::test]
fn hover_selects_and_click_confirms(cx: &mut TestAppContext) {
    let (host, confirmed, vcx) = window(cx, vec![(None, rows("row", 30))]);
    // Scroll the list to its end, so the top row shown is clipped by the list's edge.
    keys(vcx, "up");
    assert_eq!(selected(&host, vcx), ix(0, 29));
    let listed = list_bounds(vcx);
    let visible: Vec<_> = tree(vcx)
        .into_iter()
        .filter(|s| s.role() == Some(Role::ListBoxOption) && s.visible())
        .collect();
    let top = visible
        .iter()
        .min_by(|a, b| {
            a.bounds()
                .top()
                .partial_cmp(&b.bounds().top())
                .expect("finite")
        })
        .expect("rows drawn");
    let label = top.label().expect("named").to_owned();
    let before = top.bounds();
    let at = gpui::point(
        before.center().x,
        before.bottom().max(listed.top()) - px(2.),
    );
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.run_until_parked();
    let row: usize = label
        .rsplit(' ')
        .next()
        .and_then(|n| n.parse().ok())
        .expect("row n");
    assert_eq!(
        selected(&host, vcx),
        ix(0, row),
        "hover highlights the row under the pointer"
    );
    assert_eq!(
        node(vcx, &label).map(|s| s.bounds()),
        Some(before),
        "a hover doesn't scroll"
    );
    vcx.simulate_click(at, Modifiers::none());
    vcx.run_until_parked();
    assert_eq!(*confirmed.borrow(), vec![ListIx { section: 0, row }]);
}

#[gpui::test]
fn the_highlight_stays_in_view(cx: &mut TestAppContext) {
    let (host, _, vcx) = window(cx, vec![(Some("Many"), rows("row", 40))]);
    let check = |vcx: &mut VisualTestContext, host: &Entity<Host>, what: &str| {
        let row = selected(host, vcx).expect("a highlight").row;
        let listed = list_bounds(vcx);
        let shown = node(vcx, &format!("row {row}"))
            .unwrap_or_else(|| panic!("{what}: row {row} drawn"))
            .bounds();
        assert!(
            shown.top() >= listed.top() && shown.bottom() <= listed.bottom(),
            "{what}: row {row} at {shown:?} inside {listed:?}"
        );
    };
    for n in 0..15 {
        keys(vcx, "down");
        check(vcx, &host, &format!("down {n}"));
    }
    keys(vcx, "up");
    check(vcx, &host, "up");
    for n in 0..16 {
        keys(vcx, "up");
        check(vcx, &host, &format!("up {n}"));
    }
    assert_eq!(
        selected(&host, vcx),
        ix(0, 38),
        "wrapped to the end and back up"
    );
}

#[gpui::test]
fn redraws_keep_or_reset_the_highlight(cx: &mut TestAppContext) {
    let (host, _, vcx) = window(cx, vec![(None, rows("row", 30))]);
    keys(vcx, "up up");
    assert_eq!(selected(&host, vcx), ix(0, 28));
    // New rows where the highlighted item still exists: it stays (a search's results arriving).
    host.update(vcx, |h, cx| {
        h.groups = vec![(None, rows("new", 30))];
        cx.notify();
    });
    vcx.run_until_parked();
    assert_eq!(
        selected(&host, vcx),
        ix(0, 28),
        "the same item index stays highlighted"
    );
    let listed = list_bounds(vcx);
    let shown = node(vcx, "new 28")
        .expect("the kept row is still drawn")
        .bounds();
    assert!(
        shown.top() >= listed.top() && shown.bottom() <= listed.bottom(),
        "new rows keep the highlighted row in view: {shown:?} inside {listed:?}"
    );
    // Fewer rows: the item is gone, so the first one takes the highlight.
    host.update(vcx, |h, cx| {
        h.groups = vec![(None, rows("few", 3))];
        cx.notify();
    });
    vcx.run_until_parked();
    assert_eq!(
        selected(&host, vcx),
        ix(0, 0),
        "a gone item hands the highlight to the first"
    );
    // Back to many, scrolled to the end, then select_first: the first row is highlighted and in view.
    host.update(vcx, |h, cx| {
        h.groups = vec![(None, rows("row", 30))];
        cx.notify();
    });
    vcx.run_until_parked();
    keys(vcx, "up");
    assert!(node(vcx, "row 0").is_none(), "scrolled away from the top");
    let state = host.read_with(vcx, |h, _| h.state.clone());
    state.update(vcx, |s, cx| s.select_first(cx));
    vcx.run_until_parked();
    assert_eq!(selected(&host, vcx), ix(0, 0));
    assert!(
        node(vcx, "row 0").is_some(),
        "select_first scrolls back to the top"
    );
    // No rows: nothing is highlighted.
    host.update(vcx, |h, cx| {
        h.groups = Vec::new();
        cx.notify();
    });
    vcx.run_until_parked();
    assert_eq!(selected(&host, vcx), None);
}

#[gpui::test]
fn rows_are_named_options_of_a_listbox(cx: &mut TestAppContext) {
    let (_, _, vcx) = window(cx, two_groups());
    keys(vcx, "down");
    let mut options: Vec<_> = tree(vcx)
        .into_iter()
        .filter(|s| s.role() == Some(Role::ListBoxOption) && s.visible())
        .collect();
    options.sort_by(|a, b| {
        a.bounds()
            .top()
            .partial_cmp(&b.bounds().top())
            .expect("finite")
    });
    let names: Vec<_> = options.iter().filter_map(|s| s.label()).collect();
    assert_eq!(names, ["a 0", "a 1", "b 0", "b 1"]);
    let picked: Vec<_> = options
        .iter()
        .filter(|s| s.selected() == Some(true))
        .filter_map(|s| s.label())
        .collect();
    assert_eq!(picked, ["a 1"], "exactly the highlighted row is selected");
    let list = tree(vcx)
        .into_iter()
        .filter(|s| s.role() == Some(Role::ListBox))
        .count();
    assert_eq!(list, 1, "one listbox");
}

#[gpui::test]
fn enter_confirms_after_the_dispatch(cx: &mut TestAppContext) {
    let (_, confirmed, vcx) = window(cx, two_groups());
    let enter = gpui::Keystroke::parse("enter").expect("a key");
    let log = confirmed.clone();
    let during = vcx.update(move |window, cx| {
        window.dispatch_keystroke(enter, cx);
        log.borrow().len()
    });
    assert_eq!(
        during, 0,
        "nothing is confirmed while the key is dispatched"
    );
    vcx.run_until_parked();
    assert_eq!(*confirmed.borrow(), vec![ListIx { section: 0, row: 0 }]);
}
