//! Acceptance (#159): two side chats opened empty get different names, in their tabs and in the details list.

use super::*;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};

#[gpui::test]
fn empty_side_chats_are_numbered(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    for n in 1..=2 {
        thread.update(cx, |_, cx| {
            cx.emit(ThreadViewEvent::Side(SideAsk::New(None)))
        });
        wait_until(cx, "the side chat pane", |cx| {
            ws.read_with(cx, |ws, _| ws.side_chats.len() == n)
        });
    }
    cx.run_until_parked();
    let mut tabs: Vec<String> = ws.read_with(cx, |ws, cx| {
        ws.side_chats
            .iter()
            .map(|p| p.read(cx).view.read(cx).title().to_string())
            .collect()
    });
    tabs.sort();
    assert_eq!(tabs, ["Side chat", "Side chat 2"]);
    let mut listed: Vec<String> = thread.read_with(cx, |t, _| {
        t.details
            .side_chats
            .iter()
            .map(|(_, t)| t.to_string())
            .collect()
    });
    listed.sort();
    assert_eq!(listed, tabs);
}

/// #174 (escaped #159: the names differed, the narrow tabs drew the same "Side…"): at a narrow tools panel with Files
/// open beside them, the two side chat tabs draw different text, and each keeps its whole title in its accessible name
/// and its hover tooltip.
#[gpui::test]
fn numbered_side_chat_tabs_stay_apart_at_a_narrow_panel(cx: &mut gpui::TestAppContext) {
    use crate::ui::dock::DockPlacement;
    use crate::ui::test_support::snapshots;
    use gpui::{Modifiers, Role, px};
    let f = fixture();
    let (ws, thread, cx) = crate::workspace::worktree_thread_test::open_thread_with(&f, true, cx);
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    for n in 1..=2 {
        thread.update(cx, |_, cx| {
            cx.emit(ThreadViewEvent::Side(SideAsk::New(None)))
        });
        wait_until(cx, "the side chat pane", |cx| {
            ws.read_with(cx, |ws, _| ws.side_chats.len() == n)
        });
    }
    cx.dispatch_action(crate::workspace::files::OpenFileTree);
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |d, cx| {
            d.set_dock_size(DockPlacement::Right, px(260.), window, cx)
        })
    });
    cx.run_until_parked();

    let drawn = |title: &str| {
        crate::workspace::shown_text::shown(&format!("side-chat-tab {title}"))
            .into_iter()
            .next()
            .map(|(text, _)| text)
            .unwrap_or_else(|| panic!("the {title:?} tab drew no title"))
    };
    let (one, two) = (drawn("Side chat"), drawn("Side chat 2"));
    assert!(
        one.contains('…') || two.contains('…'),
        "precondition: the narrow strip cuts a side chat tab ({one:?}, {two:?})"
    );
    assert_ne!(one, two, "SAME_CUT: both side chat tabs draw {one:?}");

    for (ix, title) in ["Side chat", "Side chat 2"].into_iter().enumerate() {
        // Shown first: the strip may have scrolled it out past the "+" and Files (#260 put the "+" last).
        let id: crate::ui::dock::PanelId =
            ws.read_with(cx, |ws, _| ws.side_chats[ix].entity_id().into());
        ws.update_in(cx, |ws, window, cx| {
            ws.dock.update(cx, |d, cx| d.select_panel(id, window, cx))
        });
        for _ in 0..2 {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
        let snaps = cx.update(|window, _| snapshots(window));
        let tab = snaps
            .iter()
            .find(|s| s.role() == Some(Role::Tab) && s.label() == Some(title))
            .unwrap_or_else(|| panic!("NAME_CUT: no tab named {title:?}"));
        cx.simulate_mouse_move(tab.bounds().center(), None, Modifiers::none());
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        assert!(
            cx.debug_bounds(Box::leak(format!("tooltip: {title}").into_boxed_str()))
                .is_some(),
            "TOOLTIP_CUT: hovering the {title:?} tab shows no tooltip with its whole title"
        );
    }
}
