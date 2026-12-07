//! The timeline follows its end like a chat: an opened thread shows its latest rows, new rows keep it at the end,
//! and a user who scrolled up stays where they are until they scroll back down or send.

use super::multi_window_test::seed;
use super::thread_model::Record;
use super::threads_test::{fixture, open_workspace, setup};
use super::*;
use gpui::{ListOffset, TestAppContext};

#[gpui::test]
fn an_opened_thread_follows_its_end_until_the_user_scrolls_up(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let id = seed(&f.store, &f.project_dir);
    {
        let mut s = f.store.lock().expect("store");
        for n in 0..200 {
            let (kind, payload) = Record::Prompt(format!("message {n}")).to_row();
            s.append_event(id, kind, &payload).expect("event");
        }
    }
    let (ws, cx) = open_workspace(&f, cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.open_thread(&OpenThread { id }, window, cx)
    });
    cx.run_until_parked();
    let view = cx
        .update(|_, cx| ws.read(cx).open_view(id, cx))
        .expect("open");
    assert!(
        view.read_with(cx, |v, _| v.own_list().is_following_tail()),
        "an opened thread shows its end"
    );

    // The user scrolls up: a new row doesn't pull them down.
    view.read_with(cx, |v, _| {
        v.own_list().scroll_to(ListOffset {
            item_ix: 20,
            offset_in_item: gpui::px(0.),
        })
    });
    view.update(cx, |v, cx| v.push(&Record::Prompt("one more".into()), cx));
    cx.run_until_parked();
    let (top, following) = view.read_with(cx, |v, _| {
        (
            v.own_list().logical_scroll_top().item_ix,
            v.own_list().is_following_tail(),
        )
    });
    assert_eq!((top, following), (20, false), "a scrolled-up reader stays put");
}

#[gpui::test]
fn find_reveals_an_early_match_in_a_followed_thread(cx: &mut TestAppContext) {
    use super::thread_find::{FindHost as _, matches};
    use super::thread_items::ItemsView as _;
    setup(cx);
    let f = fixture(true);
    let id = seed(&f.store, &f.project_dir);
    {
        let mut s = f.store.lock().expect("store");
        for n in 0..200 {
            let text = if n == 3 { "the needle".to_string() } else { format!("message {n}") };
            let (kind, payload) = Record::Prompt(text).to_row();
            s.append_event(id, kind, &payload).expect("event");
        }
    }
    let (ws, cx) = open_workspace(&f, cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.open_thread(&OpenThread { id }, window, cx)
    });
    cx.run_until_parked();
    let view = cx
        .update(|_, cx| ws.read(cx).open_view(id, cx))
        .expect("open");
    let ix = view.update(cx, |v, cx| {
        let found = matches(v.items(), "needle", &|_, t| t.to_owned());
        let ix = found[0];
        let find = v.find_mut();
        find.matches = found;
        find.query = "needle".into();
        find.active = 0;
        v.reveal_match(cx);
        ix
    });
    cx.run_until_parked();
    let (top, following) = view.read_with(cx, |v, _| {
        (
            v.own_list().logical_scroll_top().item_ix,
            v.own_list().is_following_tail(),
        )
    });
    assert!(
        !following && top <= ix,
        "find left the match out of view: match row {ix}, top {top}, following {following}"
    );
}

#[gpui::test]
fn a_new_ask_brings_a_scrolled_up_reader_to_it(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let id = seed(&f.store, &f.project_dir);
    {
        let mut s = f.store.lock().expect("store");
        for n in 0..200 {
            let (kind, payload) = Record::Prompt(format!("message {n}")).to_row();
            s.append_event(id, kind, &payload).expect("event");
        }
    }
    let (ws, cx) = open_workspace(&f, cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.open_thread(&OpenThread { id }, window, cx)
    });
    cx.run_until_parked();
    let view = cx
        .update(|_, cx| ws.read(cx).open_view(id, cx))
        .expect("open");
    view.read_with(cx, |v, _| {
        v.own_list().scroll_to(ListOffset {
            item_ix: 20,
            offset_in_item: gpui::px(0.),
        })
    });
    // Permission asks, questions and plans all arrive as one event; its Allow and Deny must be in view.
    let ask = Record::Agent(skyelab_agent::Event::Permission {
        id: "p-1".into(),
        tool: "Bash".into(),
        input: serde_json::json!({"command": "make deploy"}),
    });
    view.update(cx, |v, cx| v.push(&ask, cx));
    cx.run_until_parked();
    let (top, following) = view.read_with(cx, |v, _| {
        (
            v.own_list().logical_scroll_top().item_ix,
            v.own_list().is_following_tail(),
        )
    });
    assert!(following && top > 150, "the timeline went to its end, where the ask is: top {top}");
}

#[gpui::test]
fn a_tool_whose_agent_died_shows_interrupted_not_running(cx: &mut TestAppContext) {
    use super::thread_items::ItemsView as _;
    setup(cx);
    let f = fixture(true);
    let id = seed(&f.store, &f.project_dir);
    {
        // The agent asked to run a command, then died: no result, no turn end.
        let mut s = f.store.lock().expect("store");
        let rows = [
            Record::Prompt("deploy".into()),
            Record::Agent(skyelab_agent::Event::Assistant {
                content: vec![skyelab_agent::Block::ToolUse {
                    id: "toolu_dead".into(),
                    name: "Bash".into(),
                    input: serde_json::json!({"command": "make deploy"}),
                }],
            }),
        ];
        for r in rows {
            let (kind, payload) = r.to_row();
            s.append_event(id, kind, &payload).expect("event");
        }
    }
    let (ws, cx) = open_workspace(&f, cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.open_thread(&OpenThread { id }, window, cx)
    });
    cx.run_until_parked();
    let view = cx
        .update(|_, cx| ws.read(cx).open_view(id, cx))
        .expect("open");
    assert!(
        !view.read_with(cx, |v, _| v.tool_live("toolu_dead")),
        "no agent runs that turn: the row must not spin"
    );
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |v, _| v.items.iter().any(|i| matches!(i, super::thread_model::Item::Tool(t) if t.id == "toolu_dead"))),
        "the call is in the timeline"
    );
}

/// T3 keeps each thread's scroll: a thread left scrolled up reopens where the reader was, after a close (the mark
/// is stored, so a restart reopens there too); one left at its end reopens following its end.
#[gpui::test]
fn a_reopened_thread_opens_where_the_reader_left_it(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let id = seed(&f.store, &f.project_dir);
    {
        let mut s = f.store.lock().expect("store");
        for n in 0..200 {
            let (kind, payload) = Record::Prompt(format!("message {n}")).to_row();
            s.append_event(id, kind, &payload).expect("event");
        }
    }
    let (ws, cx) = open_workspace(&f, cx);
    let open = |cx: &mut gpui::VisualTestContext| {
        ws.update_in(cx, |ws, window, cx| {
            ws.open_thread(&OpenThread { id }, window, cx)
        });
        cx.run_until_parked();
        cx.update(|_, cx| ws.read(cx).open_view(id, cx))
            .expect("open")
    };
    let close = |view: &Entity<ThreadView>, cx: &mut gpui::VisualTestContext| {
        ws.update_in(cx, |ws, window, cx| ws.close_thread(view, window, cx));
        cx.run_until_parked();
    };
    let mark = |cx: &mut gpui::VisualTestContext| {
        let _ = cx;
        f.store.lock().expect("store").scroll_mark(id).expect("read")
    };

    let view = open(cx);
    view.read_with(cx, |v, _| {
        v.own_list().scroll_to(ListOffset {
            item_ix: 20,
            offset_in_item: gpui::px(5.),
        })
    });
    close(&view, cx);
    drop(view);
    crate::test_wait::wait_until(cx, "the mark stored", |cx| mark(cx) == Some((20, 5.)));

    let view = open(cx);
    let top = view.read_with(cx, |v, _| {
        let top = v.own_list().logical_scroll_top();
        (top.item_ix, f32::from(top.offset_in_item), v.own_list().is_following_tail())
    });
    assert_eq!(top, (20, 5., false), "reopened where the reader left it");

    // Back at the end: the mark clears and the thread follows its end again.
    view.update(cx, |v, cx| {
        v.own_list().scroll_to_end();
        cx.notify(); // the end is reached when the list next lays out
    });
    cx.run_until_parked();
    close(&view, cx);
    drop(view);
    crate::test_wait::wait_until(cx, "the mark cleared", |cx| mark(cx).is_none());
    let view = open(cx);
    assert!(view.read_with(cx, |v, _| v.own_list().is_following_tail()));
}
