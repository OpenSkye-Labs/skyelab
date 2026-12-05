//! #290 item 3: the empty Scheduled tasks page has one "New task", and the Scheduler settings button is a real
//! dropdown trigger (a screen reader's Click opens it, not only a mouse down).

use super::test_util::{open, rig};
use crate::ui::test_support::{focused_node, snapshots};
use crate::workspace::focus_rig::press;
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
    assert_eq!(
        labelled(cx, "New task"),
        1,
        "TWO_NEW_TASK: header and empty state both draw one"
    );
    // Enter on the trigger still opens the settings (the kit's dropdown trigger keeps its Tab stop).
    let mut on_it = false;
    for _ in 0..40 {
        press(cx, "tab");
        let focused = cx.update(|window, _| focused_node(window));
        if focused
            .and_then(|n| n.label().map(str::to_owned))
            .as_deref()
            == Some("Scheduler settings")
        {
            on_it = true;
            break;
        }
    }
    assert!(on_it, "NOT_A_STOP: Tab never reaches Scheduler settings");
    press(cx, "enter");
    assert_eq!(
        labelled(cx, "Run missed tasks at start"),
        1,
        "NO_OPEN: Enter on the trigger opens nothing"
    );
}

/// A kit `Button` drawn as a bare `ui::Popover` trigger has no on_click, so it gets no AX Click (#290: the Scheduler
/// settings button answered only "ScrollTo, SetFocus"); `Button::dropdown_popover` wires one. Headless tests build no
/// AX tree, so this guards the source.
#[test]
fn no_button_is_a_bare_popover_trigger() {
    let mut hits = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src"
    ))];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("read src") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let name = path.to_string_lossy().into_owned();
            if !name.ends_with(".rs") || name.ends_with("_test.rs") {
                continue;
            }
            let src = std::fs::read_to_string(&path).expect("read file");
            for (at, _) in src.match_indices("Popover::new(") {
                let after = &src[at..(at + 400).min(src.len())];
                let trigger = after.split(".content").next().unwrap_or(after);
                if trigger.contains("Button::new(") {
                    hits.push(name.clone());
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "BARE_POPOVER_BUTTON: use Button::dropdown_popover in {hits:?}"
    );
}
