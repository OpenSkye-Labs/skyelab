//! Acceptance (#69): at the default 1200×800 window with the sidebar and the tools panel open, the account stays
//! identifiable (the header's and the status bar's chips draw its name in full; the breadcrumb gives way first),
//! and the chat keeps the width its composer needs for its full control row.

use super::script_form_fit::by_id;
use super::thread_worktree::OpenChanges;
use super::*;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use crate::workspace::layout::ToggleRightPanel;
use gpui::{px, size};

/// The chip's own room around its label: the 6 px dot, then its gap and its padding each side (each 0.375 rem).
fn chip_chrome(cx: &mut VisualTestContext) -> gpui::Pixels {
    cx.update(|window, _| px(6.) + window.rem_size() * 1.125)
}

fn natural(text: &str, cx: &mut VisualTestContext) -> gpui::Pixels {
    let text = text.to_owned();
    cx.update(|window, _| {
        let mut style = window.text_style();
        style.font_weight = gpui::FontWeight::MEDIUM; // the badge label's weight
        let run = style.to_run(text.len());
        window
            .text_system()
            .shape_line(
                text.into(),
                crate::ui::META.to_pixels(window.rem_size()),
                &[run],
                None,
            )
            .width
    })
}

#[gpui::test]
fn the_account_chip_keeps_its_name_at_the_default_window(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let mut config = AccountsConfig::load(&f.accounts_path).expect("load");
    config.accounts[0].label = "Claude long-account-name".into();
    config.save(&f.accounts_path).expect("save");
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    ws.update_in(cx, |ws, window, cx| {
        ws.rename_thread(
            id,
            "Explain the parser's error recovery and how it resyncs after a bad token".into(),
            window,
            cx,
        )
    });
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    if !ws.read_with(cx, |ws, cx| {
        ws.dock.read(cx).is_dock_open(DockPlacement::Right)
    }) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    assert!(
        ws.read_with(cx, |ws, cx| ws.dock_width(DockPlacement::Right, cx)) > px(0.),
        "precondition: the tools panel is open"
    );
    assert!(
        ws.read_with(cx, |ws, cx| ws.dock_width(DockPlacement::Left, cx)) > px(0.),
        "SIDEBAR_CLOSED: the sidebar gave way instead of the tools panel"
    );

    // The chip's label keeps its natural width up to 160 px.
    let want = natural("Claude long-account-name", cx).min(px(160.)) + chip_chrome(cx);
    let header = by_id(cx, "thread-header-account").expect("header chip");
    assert!(
        header.size.width + px(1.) >= want,
        "HEADER_CHIP_CUT: {:?} wide, the label needs {want:?}",
        header.size.width
    );
    let status = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Account: Claude long-account-name") && s.visible())
        .map(|s| s.bounds())
        .expect("status bar account button");
    assert!(
        status.size.width + px(1.) >= want,
        "STATUS_CHIP_CUT: {:?} wide, needs {want:?}",
        status.size.width
    );
    let title = by_id(cx, "thread-header-title").expect("title");
    assert!(
        title.size.width
            < natural(
                "Explain the parser's error recovery and how it resyncs after a bad token",
                cx
            ),
        "precondition: the long title is the one truncated"
    );

    let center = ws.read_with(cx, |ws, cx| {
        px(1200.)
            - crate::ui::RAIL_W
            - ws.dock_width(DockPlacement::Left, cx)
            - ws.dock_width(DockPlacement::Right, cx)
    });
    assert!(
        center >= px(608.),
        "CHAT_SQUEEZED: the thread page got {center:?}"
    );
    let card = by_id(cx, "composer-card").expect("composer");
    assert!(
        card.size.width >= px(560.),
        "COMPOSER_COMPACT: the composer card is {:?}, under its full control row's 560",
        card.size.width
    );
}
