//! #290 item 3: the empty Scheduled tasks page has one "New task", and the Scheduler settings button is a real
//! dropdown trigger (a screen reader's Click opens it, not only a mouse down).

use super::test_util::{open, rig};
use crate::ui::test_support::snapshots;
use gpui::{TestAppContext, VisualTestContext};

fn labelled(cx: &mut VisualTestContext, label: &str) -> usize {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible() && s.label() == Some(label))
        .count()
}

#[gpui::test]
fn the_empty_page_has_one_new_task_and_a_pressable_settings_button(cx: &mut TestAppContext) {
    let rig = rig(true);
    let (_ws, cx) = open(&rig, cx);
    cx.dispatch_action(crate::workspace::OpenScheduledTasks);
    cx.run_until_parked();
    assert_eq!(labelled(cx, "New task"), 1, "TWO_NEW_TASK: header and empty state both draw one");
    let tree = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("the window's AX tree");
    let tree: serde_json::Value = serde_json::from_str(&tree).expect("json");
    let node = find(&tree, "Scheduler settings").expect("the settings button in the AX tree");
    let actions = node.to_string();
    assert!(actions.contains("Click"), "NO_AX_CLICK: {actions}");
}

fn find<'a>(v: &'a serde_json::Value, label: &str) -> Option<&'a serde_json::Value> {
    match v {
        serde_json::Value::Object(m) => {
            if m.values().any(|x| x.as_str() == Some(label)) {
                return Some(v);
            }
            m.values().find_map(|x| find(x, label))
        }
        serde_json::Value::Array(a) => a.iter().find_map(|x| find(x, label)),
        _ => None,
    }
}
