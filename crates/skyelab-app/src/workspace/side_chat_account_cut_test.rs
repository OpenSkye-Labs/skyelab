//! #178: in a narrow side chat (the 280 px right dock of a 900 px window) the footer's account chip is cut inside the
//! footer instead of running past the window, and still says the whole name on hover and to screen readers. #184: the
//! cut keeps a readable name, never a stub; and since the composer's chip is the window's only one (#69), never the
//! dot alone either.

use super::side_chat::SideAsk;
use super::thread::ThreadViewEvent;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use crate::workspace::worktree_thread_test::{Fixture, fixture, open_thread, send, wait_until};
use gpui::{Bounds, EntityId, Entity, Modifiers, Pixels, VisualTestContext, px, size};

pub(super) const LONG: &str = "Claude long-account-name for the platform team";

/// A side chat on the right of a `window` wide window, its dock `dock` wide, under an account named [`LONG`];
/// returns the workspace, the side chat's view id (its footer's selectors end in it) and the window.
pub(super) fn side_chat<'a>(
    f: &mut Fixture,
    window: Pixels,
    dock: Pixels,
    cx: &'a mut gpui::TestAppContext,
) -> (Entity<super::Workspace>, EntityId, &'a mut VisualTestContext) {
    f.config.accounts[0].label = LONG.into();
    let (ws, thread, cx) = open_thread(f, cx);
    cx.simulate_resize(size(window, px(800.)));
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update(cx, |_, cx| cx.emit(ThreadViewEvent::Side(SideAsk::New(None))));
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    let side = ws
        .read_with(cx, |ws, cx| ws.side_chats.first().map(|s| s.read(cx).view.clone()))
        .expect("the side chat's thread view");
    with_meter(&thread, cx);
    with_meter(&side, cx);
    resize_dock(&ws, dock, cx);
    let id = side.entity_id();
    (ws, id, cx)
}

/// The context meter real Claude reports after a turn (12% of 200k): fit tests draw it, as every real composer does
/// (#236: tests without it left the account room it never has).
pub(super) fn with_meter(view: &Entity<super::thread::ThreadView>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.context.tokens = Some(24_000);
        v.context.windows = vec![(None, 200_000)];
        cx.notify();
    });
    cx.run_until_parked();
}

/// Fails unless the composer of view `id` drew its context meter this frame.
pub(super) fn assert_meter_drew(id: EntityId, cx: &mut VisualTestContext) {
    crate::ui::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        !crate::ui::shown_text::shown(&format!("footer-context-text-{id}")).is_empty(),
        "METER_MISSING: the composer {id:?} drew no context meter"
    );
}

pub(super) fn resize_dock(ws: &Entity<super::Workspace>, dock: Pixels, cx: &mut VisualTestContext) {
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |d, cx| d.set_dock_size(DockPlacement::Right, dock, window, cx))
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

pub(super) fn by(cx: &mut VisualTestContext, name: &str, id: EntityId) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(format!("{name}-{id}").into_boxed_str()))
}

#[gpui::test]
fn a_narrow_side_chat_cuts_its_account_inside_the_footer(cx: &mut gpui::TestAppContext) {
    let mut f = fixture();
    let (_ws, id, cx) = side_chat(&mut f, px(900.), px(280.), cx);
    assert_meter_drew(id, cx);
    let width = cx.update(|window, _| window.viewport_size().width);
    let chip = by(cx, "footer-account", id).expect("the side chat footer's account chip");
    // The last footer item sits at the footer's right end (`ml_auto`): the account must end before it does.
    let end = by(cx, "footer-item-3", id).expect("the footer's right group");
    assert!(
        end.right() <= width + px(0.5),
        "FOOTER_SPILLS: the side chat footer ends at {end:?}, past the {width:?} window"
    );
    assert!(
        chip.right() <= end.right() + px(0.5),
        "ACCOUNT_SPILLS: the account chip {chip:?} runs past its footer's end {end:?} (window {width:?})"
    );
    assert!(chip.size.width >= px(24.), "ACCOUNT_GONE: the account chip is {chip:?}");
    // The chip is narrower than its name alone, so the badge's truncating label draws it cut (the live check saw "…").
    let name = cx.update(|window, _| {
        let run = window.text_style().to_run(LONG.len());
        let size = crate::ui::META.to_pixels(window.rem_size());
        window.text_system().shape_line(LONG.into(), size, &[run], None).width
    });
    assert!(chip.size.width < name, "NOT_CUT: the chip {chip:?} has room for the whole name ({name:?})");
    // Cut, never to a stub (#184: the live check saw "…" and passed it): at least six letters.
    crate::ui::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let drawn = crate::ui::shown_text::shown_at(&format!("account-name:{LONG}"));
    let in_chip: Vec<_> = drawn.iter().filter(|(_, at)| chip.contains(&at.center())).collect();
    assert!(!in_chip.is_empty(), "DOT_ONLY: the side chat's account chip drew no name");
    assert!(
        in_chip.iter().all(|(t, _)| !crate::ui::shown_text::is_stub(t)),
        "STUB: the side chat's account chip drew {in_chip:?}"
    );

    // Its whole name stays its accessible name, and shows on hover.
    let named = format!("Account: {LONG}");
    let snap = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(named.as_str()) && s.bounds() == chip)
        .unwrap_or_else(|| panic!("NAME_CUT: the side chat's account chip isn't named {named:?}"));
    cx.simulate_mouse_move(snap.bounds().center(), None, Modifiers::none());
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds(Box::leak(format!("tooltip: {LONG}").into_boxed_str())).is_some(),
        "TOOLTIP_MISSING: hovering the cut account chip shows no tooltip with its whole name"
    );
}
