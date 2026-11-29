use crate::{self as ui, SkyeIcon};
use gpui::{
    Context, Entity, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, div, px,
};

gpui::actions!(menu_parity_test, [Act]);

const CASES: [&str; 11] = [
    "plain",
    "checks",
    "icon",
    "label",
    "disabled",
    "binding",
    "min_w",
    "min_w_over",
    "right",
    "submenu",
    "element",
];

fn ours(case: &str, window: &mut Window, cx: &mut gpui::App) -> Entity<ui::PopupMenu> {
    use ui::PopupMenuItem as Item;
    let case = case.to_owned();
    ui::PopupMenu::build(window, cx, move |m, window, cx| match case.as_str() {
        "plain" => m
            .item(Item::new("Copy message to the clipboard"))
            .item(Item::new("Copy as plain text, no markdown")),
        "checks" => m
            .item(Item::new("Opus 4.5 with extended thinking").checked(true))
            .item(Item::new("Sonnet 4.5, the account default")),
        "icon" => m
            .menu_with_icon("Save current view…", SkyeIcon::Plus, Box::new(Act))
            .menu("Delete the saved view", Box::new(Act)),
        "label" => m
            .label("Permissions")
            .item(Item::new("Ask before every command runs"))
            .separator()
            .item(Item::new("Bypass every permission prompt")),
        "disabled" => m
            .item(Item::new("Rename this terminal tab"))
            .item(Item::new("Close this tab and its shell").disabled(true)),
        "binding" => m
            .menu("Run the bound action now", Box::new(Act))
            .menu("Settle this thread for now", Box::new(Act)),
        "min_w" => m
            .min_w(px(220.))
            .menu_with_check("All projects", true, Box::new(Act)),
        "min_w_over" => m.min_w(px(220.)).menu_with_check(
            "A project with a much longer name than fits",
            true,
            Box::new(Act),
        ),
        "right" => m
            .checks_right()
            .item(Item::new("Ask before every command runs").checked(true))
            .item(Item::new("Bypass every permission prompt")),
        "submenu" => m.menu("Settle this thread for now", Box::new(Act)).submenu(
            "Snooze until tomorrow morning",
            window,
            cx,
            |m, _, _| m.menu("Tonight, at six in the evening", Box::new(Act)),
        ),
        _ => m.item(Item::element("Ask", |_, _| {
            div()
                .w(px(300.))
                .py_0p5()
                .child("Ask before every command, with a note")
        })),
    })
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Our menus, each case in a column; their sizes must be the ones gpui-component's took (frozen in 8j-1).
struct Menus(Vec<Entity<ui::PopupMenu>>);

impl Render for Menus {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut col = div().flex().flex_col().items_start().gap_2();
        for (i, menu) in self.0.iter().enumerate() {
            col = col.child(
                div()
                    .debug_selector(move || format!("ours-{i}"))
                    .child(menu.clone()),
            );
        }
        col
    }
}

#[gpui::test]
fn our_menus_take_the_same_size_as_gpui_components(cx: &mut TestAppContext) {
    ui::button_test::setup(cx);
    cx.update(|cx| cx.bind_keys([KeyBinding::new("cmd-k", Act, None)]));
    let (_view, vcx) =
        cx.add_window_view(|window, cx| Menus(CASES.iter().map(|c| ours(c, window, cx)).collect()));
    vcx.run_until_parked();
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (i, case) in CASES.iter().enumerate() {
        let b = vcx
            .debug_bounds(leak(format!("ours-{i}")))
            .expect("ours drawn");
        record.check(case, format!("{:?}", b.size));
    }
    record.finish();
}
