use crate::{self as ui, ContextMenuExt as _};
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    Modifiers, MouseButton, ParentElement as _, Pixels, Point, Render, Role, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px,
};
use gpui_base::test_support::{ElementSnapshot, snapshots};

gpui::actions!(context_menu_test, [Act]);

struct Area {
    focus: FocusHandle,
    empty: bool,
    renders: usize,
}

impl Render for Area {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        let empty = self.empty;
        div()
            .id("area")
            .size_full()
            .track_focus(&self.focus)
            .child(format!("renders {}", self.renders))
            .context_menu(move |menu, _, _| {
                if empty {
                    menu
                } else {
                    menu.menu("Alpha", Box::new(Act))
                }
            })
    }
}

fn window(empty: bool, cx: &mut TestAppContext) -> (Entity<Area>, &mut VisualTestContext) {
    ui::test_support::setup(cx);
    let area = cx.update(|cx| {
        cx.new(|cx| Area {
            focus: cx.focus_handle(),
            empty,
            renders: 0,
        })
    });
    let root = area.clone();
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(root.clone().into(), window, cx));
    let focus = vcx.update(|_, cx| area.read(cx).focus.clone());
    vcx.update(|window, cx| focus.focus(window, cx));
    vcx.run_until_parked();
    (area, vcx)
}

fn menus(vcx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    vcx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(Role::Menu) && s.visible())
        .collect()
}

fn right_click(vcx: &mut VisualTestContext, at: Point<Pixels>) {
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    vcx.run_until_parked();
}

fn near(a: Point<Pixels>, b: Point<Pixels>) -> bool {
    (a.x - b.x).abs() <= px(1.) && (a.y - b.y).abs() <= px(1.)
}

#[gpui::test]
fn it_opens_at_the_pointer_and_survives_a_redraw(cx: &mut TestAppContext) {
    let (area, vcx) = window(false, cx);
    let at = point(px(100.), px(80.));
    right_click(vcx, at);
    let open = menus(vcx);
    assert_eq!(open.len(), 1);
    assert!(near(open[0].bounds().origin, at), "{:?}", open[0].bounds());

    let before = area.read_with(vcx, |a, _| a.renders);
    area.update(vcx, |_, cx| cx.notify());
    vcx.run_until_parked();
    assert!(area.read_with(vcx, |a, _| a.renders) > before, "the view drew again");
    assert_eq!(menus(vcx).len(), 1, "a redraw keeps the menu open");

    vcx.simulate_keystrokes("escape");
    vcx.run_until_parked();
    assert!(menus(vcx).is_empty());
    let focus = area.read_with(vcx, |a, _| a.focus.clone());
    assert!(vcx.update(|window, _| focus.is_focused(window)), "focus is back");
}

#[gpui::test]
fn a_second_right_click_moves_the_one_menu(cx: &mut TestAppContext) {
    let (_, vcx) = window(false, cx);
    right_click(vcx, point(px(100.), px(80.)));
    let there = point(px(240.), px(160.));
    right_click(vcx, there);
    let open = menus(vcx);
    assert_eq!(open.len(), 1, "one menu, not two");
    assert!(near(open[0].bounds().origin, there), "{:?}", open[0].bounds());
}

#[gpui::test]
fn a_menu_with_no_rows_does_not_open(cx: &mut TestAppContext) {
    let (area, vcx) = window(true, cx);
    right_click(vcx, point(px(100.), px(80.)));
    assert!(menus(vcx).is_empty());
    let focus = area.read_with(vcx, |a, _| a.focus.clone());
    assert!(vcx.update(|window, _| focus.is_focused(window)), "focus stays");
}
