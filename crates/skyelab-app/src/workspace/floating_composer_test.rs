//! Acceptance (.agent/plans/2026-11-30-t3-chat-feel.md), criteria 1-4: T3's floating composer. The timeline runs
//! under the composer (its viewport reaches the bottom of the thread), yet its last row rests above everything that
//! floats there (the working line, an ask, the composer); Scroll to end sits just above that stack; the stack takes
//! the pointer (a wheel over the composer leaves the timeline alone) while the fade above it lets the wheel through;
//! a click on the card keeps the prompt focused; measuring the stack settles (nothing renders at rest).

use super::thread::ThreadView;
use super::thread_model::Record;
use super::timeline_smooth_follow_test::{frame, running_thread, settle, thread_with};
use super::*;
use gpui::{
    Bounds, Modifiers, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase,
    VisualTestContext, point, px,
};

fn bounds(selector: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
}

fn last_row_bottom(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> f32 {
    view.read_with(cx, |v, _| {
        let list = v.own_list();
        let last = list.item_count() - 1;
        list.bounds_for_item(last)
            .map_or(f32::MAX, |b| f32::from(b.bottom()))
    })
}

fn list_top(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> (usize, Pixels) {
    view.read_with(cx, |v, _| {
        let top = v.own_list().logical_scroll_top();
        (top.item_ix, top.offset_in_item)
    })
}

fn wheel_at(position: Point<Pixels>, dy: f32, cx: &mut VisualTestContext) {
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    cx.run_until_parked();
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn the_timeline_runs_under_the_composer(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let card = bounds("composer-card", cx);
    let viewport = view.read_with(cx, |v, _| v.own_list().viewport_bounds());
    assert!(
        viewport.bottom() >= card.bottom(),
        "the list's viewport reaches under the composer: viewport bottom {:?}, card bottom {:?}",
        viewport.bottom(),
        card.bottom()
    );
}

#[cfg(unix)]
#[gpui::test]
fn the_last_row_rests_above_the_floating_stack(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let stack = bounds("composer-stack", cx);
    let card = bounds("composer-card", cx);
    assert!(stack.top() <= card.top(), "the stack holds the composer");
    let bottom = last_row_bottom(&view, cx);
    assert!(
        bottom <= f32::from(stack.top()),
        "at the end the last row sits above the stack: row bottom {bottom}, stack top {:?}",
        stack.top()
    );
    // A taller stack (a docked ask, a multi-line prompt) moves the end with it.
    view.update_in(cx, |v, window, cx| {
        v.prompt
            .update(cx, |p, cx| p.set_value("one\ntwo\nthree\nfour\nfive\nsix", window, cx))
    });
    cx.run_until_parked();
    settle(cx);
    let taller = bounds("composer-stack", cx);
    assert!(taller.top() < stack.top(), "six lines make the stack taller");
    let bottom = last_row_bottom(&view, cx);
    assert!(
        bottom <= f32::from(taller.top()),
        "the last row rests above the taller stack: row bottom {bottom}, stack top {:?}",
        taller.top()
    );
}

#[cfg(unix)]
#[gpui::test]
fn scroll_to_end_sits_just_above_the_stack(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let center = view.read_with(cx, |v, _| v.own_list().viewport_bounds().center());
    wheel_at(center, 600., cx);
    for _ in 0..20 {
        frame(cx); // past the 150 ms before the pill shows
    }
    let pill = bounds("scroll-to-end", cx);
    let stack = bounds("composer-stack", cx);
    assert!(
        pill.bottom() <= stack.top(),
        "the pill is above the stack: pill bottom {:?}, stack top {:?}",
        pill.bottom(),
        stack.top()
    );
    assert!(
        stack.top() - pill.bottom() <= px(12.),
        "and close to it, as T3's (4 px over the composer): gap {:?}",
        stack.top() - pill.bottom()
    );
}

#[cfg(unix)]
#[gpui::test]
fn the_stack_takes_the_wheel_but_the_fade_lets_it_through(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let card = bounds("composer-card", cx);
    let before = list_top(&view, cx);
    wheel_at(card.center(), 200., cx);
    settle(cx);
    assert_eq!(
        list_top(&view, cx),
        before,
        "a wheel over the composer leaves the timeline where it was"
    );
    let stack = bounds("composer-stack", cx);
    // Just above the stack: the fade over the timeline, which is not a control.
    let over_fade = point(card.center().x, stack.top() - px(6.));
    wheel_at(over_fade, 200., cx);
    settle(cx);
    assert_ne!(
        list_top(&view, cx),
        before,
        "a wheel over the fade scrolls the timeline"
    );
}

#[cfg(unix)]
#[gpui::test]
fn a_docked_ask_floats_in_the_stack_above_the_last_row(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let before = bounds("composer-stack", cx);
    let ask = Record::Agent(skyelab_agent::Event::Permission {
        id: "perm-1".into(),
        tool: "Bash".into(),
        input: serde_json::json!({"command": "make deploy"}),
    });
    view.update(cx, |v, cx| v.push(&ask, cx));
    cx.run_until_parked();
    settle(cx);
    let stack = bounds("composer-stack", cx);
    let dock = bounds("ask-dock", cx);
    assert!(stack.top() < before.top(), "the ask makes the stack taller");
    assert!(
        dock.top() >= stack.top() && dock.bottom() <= stack.bottom(),
        "the approval card is inside the floating stack: dock {dock:?}, stack {stack:?}"
    );
    let bottom = last_row_bottom(&view, cx);
    assert!(
        bottom <= f32::from(stack.top()),
        "the last row rests above the ask: row bottom {bottom}, stack top {:?}",
        stack.top()
    );
}

#[cfg(unix)]
#[gpui::test]
fn a_click_on_the_card_keeps_the_prompt_focused(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    view.update_in(cx, |v, window, cx| {
        window.focus(&gpui::Focusable::focus_handle(v.prompt.read(cx), cx), cx)
    });
    cx.run_until_parked();
    let card = bounds("composer-card", cx);
    // The card's top padding, left of the text: not the text field itself.
    let pad = point(card.left() + px(6.), card.top() + px(4.));
    cx.simulate_click(pad, Modifiers::default());
    cx.run_until_parked();
    let focused = view.update_in(cx, |v, window, cx| {
        gpui::Focusable::focus_handle(v.prompt.read(cx), cx).is_focused(window)
    });
    assert!(focused, "the prompt keeps focus through a click on the card's padding");
}

#[cfg(unix)]
#[gpui::test]
fn measuring_the_stack_settles(cx: &mut TestAppContext) {
    let (_f, _view, cx) = thread_with(false, cx);
    settle(cx);
    crate::debug_renders::take_test_count("Timeline");
    crate::debug_renders::take_test_count("ThreadView");
    for _ in 0..10 {
        assert_eq!(frame(cx), 0, "nothing asks for frames at rest");
    }
    assert_eq!(crate::debug_renders::take_test_count("Timeline"), 0, "Timeline renders at rest");
    assert_eq!(crate::debug_renders::take_test_count("ThreadView"), 0, "thread view renders at rest");
}
