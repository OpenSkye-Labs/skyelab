use crate::{self as ui, Button, PopupMenuItem};
use gpui::{
    AppContext as _, Context, IntoElement, Modifiers, ParentElement as _, Render, Role,
    Styled as _, TestAppContext, VisualTestContext, Window, div,
};
use crate::test_support::snapshots;

struct Nested(std::rc::Rc<std::cell::Cell<bool>>);

impl Render for Nested {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let ran = self.0.clone();
        div()
            .size_full()
            .p_4()
            .child(
                Button::new("trigger")
                    .label("Pick")
                    .dropdown_menu(move |menu, window, cx| {
                        let ran = ran.clone();
                        menu.item(PopupMenuItem::new("Alpha")).submenu(
                            "More",
                            window,
                            cx,
                            move |menu, window, cx| {
                                let ran = ran.clone();
                                menu.submenu("Deeper", window, cx, move |menu, _, _| {
                                    let ran = ran.clone();
                                    menu.item(
                                        PopupMenuItem::new("Xi")
                                            .on_click(move |_, _, _| ran.set(true)),
                                    )
                                })
                            },
                        )
                    }),
            )
    }
}

fn menus(vcx: &mut VisualTestContext) -> usize {
    vcx.update(|window, _| snapshots(window))
        .iter()
        .filter(|s| s.role() == Some(Role::Menu) && s.visible())
        .count()
}

fn center(vcx: &mut VisualTestContext, label: &str) -> gpui::Point<gpui::Pixels> {
    vcx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .unwrap_or_else(|| panic!("{label} drawn"))
        .bounds()
        .center()
}

#[gpui::test]
fn a_click_on_the_root_keeps_a_nested_submenu_chain_open(cx: &mut TestAppContext) {
    ui::button_test::setup(cx);
    let content = cx.update(|cx| cx.new(|_| Nested(Default::default())));
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(content.clone().into(), window, cx));
    vcx.run_until_parked();
    let at = center(vcx, "Pick");
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_click(at, Modifiers::none());
    vcx.run_until_parked();
    assert_eq!(menus(vcx), 1, "the trigger opens the menu");
    vcx.simulate_keystrokes("up right right");
    vcx.run_until_parked();
    assert_eq!(menus(vcx), 3, "both submenus open");
    let more = center(vcx, "More");
    vcx.simulate_click(more, Modifiers::none());
    vcx.run_until_parked();
    assert!(
        menus(vcx) > 0,
        "a click on the root's open submenu row keeps the menu open"
    );
}

/// #65: a click in the third level runs the middle menu's click-outside check, which must not read that menu again
/// while it is being updated (a panic, so an abort in release).
#[gpui::test]
fn a_click_on_a_third_level_item_runs_it(cx: &mut TestAppContext) {
    ui::button_test::setup(cx);
    let ran = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = ran.clone();
    let content = cx.update(|cx| cx.new(|_| Nested(flag)));
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(content.clone().into(), window, cx));
    vcx.run_until_parked();
    let at = center(vcx, "Pick");
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_click(at, Modifiers::none());
    vcx.run_until_parked();
    vcx.simulate_keystrokes("up right right");
    vcx.run_until_parked();
    assert_eq!(menus(vcx), 3, "both submenus open");
    let xi = center(vcx, "Xi");
    vcx.simulate_mouse_move(xi, None, Modifiers::none());
    vcx.simulate_click(xi, Modifiers::none());
    vcx.run_until_parked();
    assert!(ran.get(), "the item ran");
    assert_eq!(menus(vcx), 0, "and the chain closed");
}
