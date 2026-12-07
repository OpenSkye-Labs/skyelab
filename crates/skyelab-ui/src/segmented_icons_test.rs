//! #310: a segmented control of icons alone (the composer's permissions) names each item for a screen reader, and
//! with focus handles Left and Right move the focus between items while Enter picks the focused one.

use super::{SegmentedControl, SkyeIcon};
use gpui::{
    Context, FocusHandle, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, accesskit::Role, div,
};
use std::{cell::RefCell, rc::Rc};

fn press(key: &str, cx: &mut gpui::VisualTestContext) {
    let stroke = cx.update(|_, cx| {
        gpui::Keystroke::parse_with_os(key, cx.platform_info().os).expect("a plain key parses")
    });
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: stroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke: stroke });
    cx.run_until_parked();
}

struct Harness {
    seen: Rc<RefCell<Vec<usize>>>,
    handles: Vec<FocusHandle>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.seen.clone();
        div().p_4().child(
            SegmentedControl::new("modes")
                .accessibility_label("Permissions")
                .icon_only_item(SkyeIcon::Ask, "Ask")
                .icon_only_item(SkyeIcon::ClipboardList, "Plan")
                .icon_only_item(SkyeIcon::ShieldOff, "Full access")
                .selected(Some(0))
                .focus_handles(self.handles.clone())
                .on_click(move |ix, _, _| seen.borrow_mut().push(*ix)),
        )
    }
}

#[gpui::test]
fn icon_items_are_named_and_arrows_move_between_them(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| Harness {
        seen: s,
        handles: (0..3).map(|_| cx.focus_handle()).collect(),
    });
    cx.run_until_parked();
    // Left to right: the snapshot's own order isn't the layout's.
    let mut items: Vec<_> = cx.update(|window, _| {
        crate::test_support::snapshots(window)
            .into_iter()
            .filter(|s| s.role() == Some(Role::RadioButton))
            .collect()
    });
    items.sort_by(|a, b| f32::from(a.bounds().left()).total_cmp(&f32::from(b.bounds().left())));
    let names: Vec<String> = items
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert_eq!(names, ["Ask", "Plan", "Full access"], "each icon has a name");

    let first = view.read_with(cx, |v, _| v.handles[0].clone());
    cx.update(|window, cx| first.focus(window, cx));
    press("right", cx);
    press("right", cx);
    press("right", cx); // past the end: stays on the last
    let on_last = view.read_with(cx, |v, _| v.handles[2].clone());
    assert!(cx.update(|window, _| on_last.is_focused(window)), "arrows moved to the last item");
    press("left", cx);
    press("enter", cx);
    assert_eq!(*seen.borrow(), [1], "Enter picks the focused item, arrows pick nothing");
}
