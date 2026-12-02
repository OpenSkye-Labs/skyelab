//! Shared rig for the focus-model tests (docs/gpui/keyboard.md, "Focus model"): a workspace with a project, stored
//! threads, a thread of finished turns, and a check that the focused stop is a named kit control on screen.

use super::manage_harness::{Rig, rig};
use super::thread::ThreadView;
use super::thread_model::Record;
use super::threads_test::wait_until;
use crate::ui::test_support::{FocusedStop, focused_stop};
use gpui::{Entity, TestAppContext, VisualTestContext, px};
use serde_json::json;
use skyelab_agent::{Block, Event};

/// The kit control holding the focus this frame, after the frame and any reveal it asked for have drawn.
pub(super) fn stop(cx: &mut VisualTestContext) -> Option<FocusedStop> {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, cx| focused_stop(window, cx))
}

/// Ends the sheet's slide: mid-slide it sits `SHEET_SLIDE` px past the window's edge, so its rightmost stop reads as
/// outside the window.
pub(super) fn settle_sheet(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(crate::ui::motion::SHEET * 2);
    cx.run_until_parked();
}

/// Resizes the window and refits the tools panel, as the app's window-bounds observer does (the rig never restores a
/// saved layout, which is what installs it).
pub(super) fn resize(r: &Rig, w: f32, h: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(gpui::size(px(w), px(h)));
    cx.run_until_parked();
    r.ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
    cx.run_until_parked();
}

/// A real key press, down and up: GPUI clicks a focused control on the key-up, which `simulate_keystrokes` never
/// sends.
pub(super) fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = cx.update(|_, cx| {
        gpui::Keystroke::parse_with_os(key, cx.platform_info().os).expect("a plain key parses")
    });
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.run_until_parked();
}

/// Why the focus isn't on a named, visible kit control inside the window, or `None` when it is.
pub(super) fn stop_problem(cx: &mut VisualTestContext) -> Option<String> {
    let focused = cx.update(|window, cx| window.focused(cx).is_some());
    let Some(s) = stop(cx) else {
        return Some(if focused {
            "the focus is on something that isn't a kit control (no name, no ring)".into()
        } else {
            "nothing has the focus".into()
        });
    };
    let viewport = cx.update(|window, _| window.viewport_size());
    let window = gpui::Bounds::new(gpui::point(px(0.), px(0.)), viewport);
    if s.name.trim().is_empty() {
        return Some(format!("a {:?} stop with no name", s.role));
    }
    if matches!(
        s.role,
        gpui::accesskit::Role::Unknown | gpui::accesskit::Role::GenericContainer
    ) {
        return Some(format!("{:?} has no control role ({:?})", s.name, s.role));
    }
    if !window.contains(&s.bounds.center()) {
        return Some(format!("{:?} at {:?} is outside the window", s.name, s.bounds));
    }
    if !s.clip.contains(&s.bounds.center()) {
        return Some(format!(
            "{:?} at {:?} is outside its clip {:?} (not visible)",
            s.name, s.bounds, s.clip
        ));
    }
    None
}

/// The focused stop's name, panicking with the problem when it isn't a named, visible kit control.
pub(super) fn named(cx: &mut VisualTestContext) -> String {
    if let Some(p) = stop_problem(cx) {
        panic!("{p}");
    }
    stop(cx).expect("checked above").name
}

/// Presses `key` until the focused stop's name satisfies `want`, at most 400 times.
pub(super) fn press_until(
    cx: &mut VisualTestContext,
    key: &str,
    want: impl Fn(&str) -> bool,
) -> String {
    for _ in 0..400 {
        if let Some(s) = stop(cx)
            && want(&s.name)
        {
            return s.name;
        }
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
    }
    panic!("{key} never reached the wanted stop");
}

/// A rig with `n` stored threads in its project, the sidebar open.
pub(super) fn rig_with_threads(n: usize, cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    let (r, cx) = rig(cx);
    for i in 0..n {
        r.thread(&format!("Thread number {i}"), cx);
        std::thread::sleep(std::time::Duration::from_millis(3)); // a defined order
    }
    (r, cx)
}

/// One finished turn: its prompt, a Bash call with its result (the work "Worked for" folds), the reply, the result.
fn turn(n: usize, reply: String) -> Vec<Record> {
    let id = format!("toolu_{n}");
    vec![
        Record::Prompt(format!("turn {n} prompt")),
        Record::Agent(Event::Assistant {
            content: vec![Block::ToolUse {
                id: id.clone(),
                name: "Bash".into(),
                input: json!({"command": format!("echo {n}")}),
            }],
        }),
        Record::Agent(Event::User {
            content: vec![Block::ToolResult {
                tool_use_id: id,
                content: json!(format!("{n}")),
                is_error: false,
                edit_start: None,
            }],
        }),
        Record::Agent(Event::Assistant {
            content: vec![Block::Text { text: reply }],
        }),
        Record::Agent(Event::Result {
            is_error: false,
            duration_ms: 4200,
            total_cost_usd: 0.01 * n as f64,
            result: None,
            prompts: n as u32,
            usage: None,
            turn_cost_usd: None,
        }),
    ]
}

/// The reporter's thread (#209): 4 finished turns, turn 2 a 70-item numbered reply, opened and scrolled to its end.
pub(super) fn four_turns(r: &Rig, cx: &mut VisualTestContext) -> Entity<ThreadView> {
    let id = r.thread("Four turns", cx);
    let view = r.open(id, cx);
    let long: String = (1..=70).map(|i| format!("{i}. Item number {i} of the list\n")).collect();
    view.update(cx, |v, cx| {
        for (n, reply) in [
            (1, "Turn one's reply.".to_owned()),
            (2, long),
            (3, "Turn three's reply.".into()),
            (4, "Turn four's reply.".into()),
        ] {
            for record in turn(n, reply) {
                v.push(&record, cx);
            }
        }
    });
    cx.run_until_parked();
    wait_until(cx, "the turns are drawn", |cx| {
        view.read_with(cx, |v, _| {
            v.items.iter().filter(|i| matches!(i, super::thread_model::Item::Done { .. })).count() == 4
        })
    });
    view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.run_until_parked();
    view
}
