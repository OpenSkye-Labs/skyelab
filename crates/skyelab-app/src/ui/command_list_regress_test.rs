use super::{CommandGroup, CommandItem, CommandList, CommandListState, ListIx};
use gpui::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    Modifiers, MouseButton, ParentElement as _, Pixels, Render, Role, ScrollDelta, ScrollEvent,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};
use gpui_base::test_support::{ElementSnapshot, snapshots};
use gpui_component::input::{Input, InputState};

struct Host {
    outer: FocusHandle,
    state: Entity<CommandListState>,
    field: Entity<InputState>,
    groups: Vec<Vec<String>>,
    ran: Vec<String>,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let this = cx.entity().downgrade();
        let mut list = CommandList::new(&self.state)
            .max_h(px(200.))
            .header(Input::new(&self.field).into_any_element())
            .on_confirm(move |ix, _, cx| {
                _ = this.update(cx, |h, _| {
                    let row = h.groups[ix.section][ix.row].clone();
                    h.ran.push(row);
                });
            });
        for rows in &self.groups {
            list = list.group(CommandGroup::new().items(rows.iter().map(|r| {
                let text = r.clone();
                CommandItem::new(r.clone()).child(move |_, _| {
                    let h = if text.starts_with("tall") { 60. } else { 20. };
                    div().h(px(h)).child(text.clone())
                })
            })));
        }
        div().track_focus(&self.outer).w(px(400.)).child(list)
    }
}

fn rows(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix} {i}")).collect()
}

fn open(
    cx: &mut TestAppContext,
    groups: Vec<Vec<String>>,
) -> (Entity<Host>, &mut VisualTestContext) {
    super::button_test::setup(cx);
    let (host, vcx) = cx.add_window_view(|window, cx| Host {
        outer: cx.focus_handle(),
        state: cx.new(|_| CommandListState::new()),
        field: cx.new(|cx| InputState::new(window, cx)),
        groups,
        ran: Vec::new(),
    });
    vcx.run_until_parked();
    let field = host.read_with(vcx, |h, _| h.field.clone());
    vcx.update(|window, cx| field.update(cx, |f, cx| f.focus(window, cx)));
    vcx.run_until_parked();
    (host, vcx)
}

fn set(host: &Entity<Host>, vcx: &mut VisualTestContext, groups: Vec<Vec<String>>) {
    host.update(vcx, |h, cx| {
        h.groups = groups;
        cx.notify();
    });
    vcx.run_until_parked();
}

fn selected(host: &Entity<Host>, vcx: &mut VisualTestContext) -> Option<ListIx> {
    let state = host.read_with(vcx, |h, _| h.state.clone());
    state.read_with(vcx, |s, _| s.selected())
}

fn tree(vcx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    vcx.update(|window, _| snapshots(window))
}

fn listed(vcx: &mut VisualTestContext) -> Bounds<Pixels> {
    let all = tree(vcx);
    let list = all.iter().find(|s| s.role() == Some(Role::ListBox));
    list.expect("SETUP_LISTBOX").bounds()
}

fn row(vcx: &mut VisualTestContext, label: &str) -> Option<Bounds<Pixels>> {
    let all = tree(vcx);
    let row = all.iter().find(|s| s.label() == Some(label) && s.visible());
    row.map(|s| s.bounds())
}

fn in_view(vcx: &mut VisualTestContext, label: &str) -> bool {
    let list = listed(vcx);
    row(vcx, label).is_some_and(|b| b.top() >= list.top() && b.bottom() <= list.bottom())
}

#[gpui::test]
fn the_first_up_reveals_the_last_of_200_rows(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec![rows("row", 200)]);
    vcx.simulate_keystrokes("up");
    vcx.run_until_parked();
    let last = ListIx {
        section: 0,
        row: 199,
    };
    assert_eq!(selected(&host, vcx), Some(last), "SETUP_HIGHLIGHT");
    assert!(in_view(vcx, "row 199"), "WRAPPED_ROW_NOT_IN_VIEW");
}

#[gpui::test]
fn rows_landing_above_keep_the_highlight_in_view(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec![rows("a", 2), rows("b", 5)]);
    vcx.simulate_keystrokes("down down down");
    vcx.run_until_parked();
    let before = row(vcx, "b 1");
    set(&host, vcx, vec![rows("a", 32), rows("b", 5)]);
    let kept = ListIx { section: 1, row: 1 };
    assert_eq!(selected(&host, vcx), Some(kept), "SETUP_HIGHLIGHT");
    assert!(in_view(vcx, "b 1"), "KEPT_ROW_NOT_IN_VIEW");
    assert_eq!(
        row(vcx, "b 1"),
        before,
        "the highlight stays where it was on screen"
    );
}

#[gpui::test]
fn arrows_still_work_after_clicking_a_row(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec![rows("row", 4)]);
    let at = row(vcx, "row 1").expect("SETUP_ROW").center();
    vcx.simulate_click(at, Modifiers::none());
    vcx.run_until_parked();
    assert_eq!(
        selected(&host, vcx),
        Some(ListIx { section: 0, row: 1 }),
        "SETUP_CLICK"
    );
    vcx.simulate_keystrokes("down");
    vcx.run_until_parked();
    assert_eq!(
        selected(&host, vcx),
        Some(ListIx { section: 0, row: 2 }),
        "KEYS_DEAD_AFTER_CLICK"
    );
}

#[gpui::test]
fn the_wheel_reaches_the_end(cx: &mut TestAppContext) {
    let (_, vcx) = open(cx, vec![rows("row", 30)]);
    let list = listed(vcx);
    for _ in 0..2 {
        vcx.simulate_event(ScrollEvent {
            position: list.center(),
            delta: ScrollDelta::Lines(point(0., -1000.)),
            ..Default::default()
        });
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
    let last = row(vcx, "row 29").expect("SETUP_LAST_ROW_DRAWN");
    assert!(
        last.bottom() <= list.bottom(),
        "LAST_ROW_CLIPPED: {last:?} in {list:?}"
    );
}

#[gpui::test]
fn a_press_on_a_replaced_row_runs_nothing(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec![rows("old", 2)]);
    let at = row(vcx, "old 1").expect("SETUP row drawn").center();
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    set(&host, vcx, vec![rows("new", 2)]);
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
    let ran = host.read_with(vcx, |h, _| h.ran.clone());
    assert!(ran.is_empty(), "STALE_ROW_RAN: pressed old 1, ran {ran:?}");
}

#[gpui::test]
fn taller_rows_landing_between_keep_the_highlight_in_view(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec![rows("a", 20)]);
    vcx.simulate_keystrokes("down down down down down");
    vcx.run_until_parked();
    set(&host, vcx, vec![rows("tall", 20)]);
    vcx.run_until_parked();
    assert_eq!(
        selected(&host, vcx),
        Some(ListIx { section: 0, row: 5 }),
        "SETUP_HIGHLIGHT"
    );
    assert!(in_view(vcx, "tall 5"), "KEPT_ROW_NOT_IN_VIEW");
}

#[gpui::test]
fn select_first_picks_from_the_new_rows(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec![Vec::new(), rows("b", 3)]);
    assert_eq!(
        selected(&host, vcx),
        Some(ListIx { section: 1, row: 0 }),
        "SETUP_HIGHLIGHT"
    );
    host.update(vcx, |h, cx| {
        h.groups = vec![rows("a", 3), rows("b", 3)];
        h.state.update(cx, |s, cx| s.select_first(cx));
        cx.notify();
    });
    vcx.run_until_parked();
    assert_eq!(
        selected(&host, vcx),
        Some(ListIx { section: 0, row: 0 }),
        "STALE_FIRST"
    );
}

fn wheel(vcx: &mut VisualTestContext, position: gpui::Point<Pixels>, by: Pixels) {
    vcx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), -by)),
        touch_phase: gpui::TouchPhase::Started,
        ..Default::default()
    });
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
}

#[gpui::test]
fn shorter_rows_keep_the_highlight_in_view(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec![rows("tall", 20)]);
    let first = row(vcx, "tall 0").expect("SETUP_ROW");
    wheel(vcx, first.center(), first.size.height * 5. + px(65.));
    let state = host.read_with(vcx, |h, _| h.state.clone());
    state.update(vcx, |s, cx| s.select(ListIx { section: 0, row: 6 }, cx));
    vcx.run_until_parked();
    vcx.simulate_mouse_move(point(px(700.), px(500.)), None, Modifiers::none());
    assert!(in_view(vcx, "tall 6"), "SETUP_HIGHLIGHT_IN_VIEW");
    set(&host, vcx, vec![rows("a", 20)]);
    assert_eq!(
        selected(&host, vcx),
        Some(ListIx { section: 0, row: 6 }),
        "SETUP_KEPT"
    );
    assert!(in_view(vcx, "a 6"), "KEPT_ROW_ABOVE_THE_VIEW");
}

#[gpui::test]
fn a_list_that_fits_does_not_bounce(cx: &mut TestAppContext) {
    let (_, vcx) = open(cx, vec![rows("row", 2)]);
    let before = row(vcx, "row 1").expect("SETUP_ROW");
    wheel(vcx, before.center(), px(300.));
    assert_eq!(row(vcx, "row 1"), Some(before), "SHORT_LIST_BOUNCED");
}

#[gpui::test]
fn select_first_wins_over_a_resting_pointer(cx: &mut TestAppContext) {
    let (host, vcx) = open(cx, vec![rows("old", 4)]);
    let at = row(vcx, "old 2").expect("SETUP_ROW").center();
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_click(at, Modifiers::none());
    vcx.run_until_parked();
    assert_eq!(
        selected(&host, vcx),
        Some(ListIx { section: 0, row: 2 }),
        "SETUP_HOVER"
    );
    host.update(vcx, |h, cx| {
        h.groups = vec![rows("new", 4)];
        h.state.update(cx, |s, cx| s.select_first(cx));
        cx.notify();
    });
    vcx.run_until_parked();
    let first = Some(ListIx { section: 0, row: 0 });
    assert_eq!(
        selected(&host, vcx),
        first,
        "RESTING_POINTER_TOOK_THE_HIGHLIGHT"
    );
}
