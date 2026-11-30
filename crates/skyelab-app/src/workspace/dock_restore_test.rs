//! Stage 5b acceptance: a settings.toml written by main before our dock engine (`8147abe11`, captured from
//! `schedule_layout_save` in a 1400x900 window) restores the same layout on it: the right dock open at 520 px, the
//! Welcome page, two terminal tabs (the first split) behind the drawer's strip, and the docks where main drew them.

use super::threads_test::{fixture, open_workspace, setup};
use super::worktree_thread_test::wait_until;
use crate::ui::dock::DockPlacement;
use gpui::{TestAppContext, point, px, size};

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/settings-main-8147abe11.toml"
);

#[gpui::test]
fn a_layout_saved_by_main_restores_the_same_docks(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    std::fs::create_dir_all(f.project_dir.join("web")).expect("mkdir");
    let text = std::fs::read_to_string(FIXTURE).expect("fixture");
    let path = f.project_dir.parent().expect("root").join("settings.toml");
    // Paths as this OS writes them (a verbatim `\\?\` Windows path takes no `/`), escaped for a TOML basic string.
    let toml = |p: &std::path::Path| p.display().to_string().replace('\\', "\\\\");
    let text = (text.replace("@PROJECT@/web", &toml(&f.project_dir.join("web"))))
        .replace("@PROJECT@", &toml(&f.project_dir));
    std::fs::write(&path, text).expect("write settings");
    let saved = skyelab_core::AppSettings::load(&path).expect("main's file loads");
    let layout = saved
        .saved_windows()
        .into_iter()
        .next()
        .expect("one window");

    let (ws, cx) = open_workspace(&f, cx);
    // 40 px wider than main's window: at 1400 the 608 px thread page (#69) takes 32 px of the 520 px dock back.
    cx.simulate_resize(size(px(1440.), px(900.)));
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| {
        // The selected project's tabs show with no thread on screen.
        ws.folder = f.project_dir.clone();
        ws.account_id = Some("acme".into());
        ws.restore_layout(Some(path.clone()), Some(&layout), window, cx)
    });
    wait_until(cx, "both saved terminals", |cx| {
        ws.read_with(cx, |ws, _| ws.terminals.len() == 2)
    });
    cx.run_until_parked();

    ws.read_with(cx, |ws, cx| {
        let dock = ws.dock.read(cx);
        let state = |at| (dock.is_dock_open(at), dock.dock_size(at));
        assert_eq!(
            state(DockPlacement::Right),
            (true, Some(px(520.))),
            "the right dock"
        );
        assert_eq!(
            state(DockPlacement::Left),
            (true, Some(px(256.))),
            "the sidebar"
        );
        assert_eq!(
            state(DockPlacement::Bottom),
            (false, Some(px(280.))),
            "the drawer, closed"
        );
        assert_eq!(ws.page.key(cx), "welcome");
        assert_eq!(ws.terminals.len(), 2, "both terminal tabs");
        let tabs: Vec<_> = ws
            .terminals
            .iter()
            .map(|t| (t.read(cx).name.clone(), t.read(cx).panes.len()))
            .collect();
        assert_eq!(
            tabs,
            [(Some("Dev".into()), 2), (None, 1)],
            "in the saved order, Dev the split one"
        );
    });
    // Where main drew the closed drawer's strip: right of the rail and sidebar, left of the right dock.
    let strip = cx
        .debug_bounds("drawer-collapsed")
        .expect("the drawer's strip");
    assert_eq!(strip.origin, point(px(304.), px(839.)));
    // Main's 576 px at 1400, plus the 40 px this window is wider.
    assert_eq!(strip.size, size(px(616.), px(30.)));

    cx.dispatch_action(super::ToggleBottomPanel);
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        assert!(ws.dock.read(cx).is_dock_open(DockPlacement::Bottom));
        assert_eq!(ws.terminals.len(), 2, "opening the drawer adds no shell");
        let shown = |i: usize| {
            let id = ws.terminals[i].entity_id().into();
            ws.dock_shows(DockPlacement::Bottom, id, cx)
        };
        assert_eq!((shown(0), shown(1)), (false, true), "the last tab shows");
    });
    let kept = ws.update_in(cx, |ws, window, _| ws.focus.is_focused(window));
    assert!(
        kept,
        "a restore and the toggle leave the focus on the window"
    );
    let first = cx
        .debug_bounds("dock-tab-0")
        .expect("the first terminal tab");
    let second = cx
        .debug_bounds("dock-tab-1")
        .expect("the second terminal tab");
    assert_eq!(
        first.origin,
        point(px(304.), px(588.)),
        "the drawer is 280 px"
    );
    assert_eq!(first.size.height, px(32.));
    assert_eq!(second.origin.y, px(588.));
    assert!(second.origin.x > first.origin.x, "side by side");
}
