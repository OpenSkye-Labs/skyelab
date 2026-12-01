//! #168: a text field's node offers AXShowMenu (its accessibility id starts with `MENU_ID_PREFIX`), and the right
//! press AXShowMenu sends at the node's centre opens its Cut/Copy/Paste menu.

use super::{TextField, TextInput};
use crate::test_support::snapshots;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement as _,
    Render, Role, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

struct Page {
    named: Entity<TextInput>,
    plain: Entity<TextInput>,
    area: Entity<TextInput>,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        div()
            .w(px(300.))
            .child(
                TextField::new(&self.named)
                    .accessibility_label("Name")
                    .accessibility_id("name-field"),
            )
            .child(TextField::new(&self.plain).accessibility_label("Plain"))
            .child(TextField::new(&self.area).accessibility_label("Notes"))
    }
}

fn page(cx: &mut TestAppContext) -> &mut VisualTestContext {
    super::button_test::setup(cx);
    let (_, vcx) = cx.add_window_view(|window, cx| Page {
        named: cx.new(|cx| TextInput::new(window, cx).default_value("abc")),
        plain: cx.new(|cx| TextInput::new(window, cx).default_value("def")),
        area: cx.new(|cx| TextInput::new(window, cx).auto_grow(2, 4).default_value("ghi")),
    });
    vcx.update(|window, _| window.activate_window());
    vcx.run_until_parked();
    vcx
}

fn field(vcx: &mut VisualTestContext, name: &str) -> crate::test_support::ElementSnapshot {
    vcx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| {
            matches!(s.role(), Some(Role::TextInput | Role::MultilineTextInput))
                && s.label() == Some(name)
        })
        .unwrap_or_else(|| panic!("the {name} field is drawn"))
}

#[gpui::test]
fn every_field_node_offers_its_menu(cx: &mut TestAppContext) {
    let vcx = page(cx);
    let prefix = crate::MENU_ID_PREFIX;
    assert_eq!(
        field(vcx, "Name").accessibility_id(),
        Some(format!("{prefix}name-field").as_str()),
        "a caller's id keeps its name after the prefix"
    );
    let (plain, notes) = (field(vcx, "Plain"), field(vcx, "Notes"));
    assert!(
        plain
            .accessibility_id()
            .is_some_and(|id| id.starts_with(&format!("{prefix}text-input-"))),
        "a field with no id of its own gets one: {:?}",
        plain.accessibility_id()
    );
    assert_ne!(plain.accessibility_id(), notes.accessibility_id(), "two fields share an id");
    assert!(
        field(vcx, "Notes")
            .accessibility_id()
            .is_some_and(|id| id.starts_with(prefix)),
        "a text area offers its menu too"
    );
}

#[gpui::test]
fn a_right_press_at_the_node_centre_opens_the_menu(cx: &mut TestAppContext) {
    let vcx = page(cx);
    for name in ["Plain", "Notes"] {
        let at = field(vcx, name).bounds().center();
        vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        vcx.run_until_parked();
        let labels: Vec<_> = vcx
            .update(|window, _| snapshots(window))
            .iter()
            .filter_map(|s| s.label().map(str::to_owned))
            .collect();
        for row in ["Cut", "Copy", "Paste", "Select All"] {
            assert!(labels.iter().any(|l| l == row), "{name}: no {row} in {labels:?}");
        }
        vcx.simulate_keystrokes("escape");
        vcx.run_until_parked();
    }
}
