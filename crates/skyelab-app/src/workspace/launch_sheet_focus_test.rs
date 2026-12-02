//! #230: a relaunch at 900×800 with the tools sheet saved open left the caret in the thread's prompt behind the
//! sheet's scrim. Typed text went into that hidden draft (and enabled Send), and Esc did nothing. On launch the keys
//! belong to the sheet: a named control inside it, typed text reaches nothing under it, and Esc closes it.

use super::focus_rig::{settle_sheet, stop_problem};
use super::manage_harness::rig;
use super::thread::ThreadView;
use super::threads_test::fake_bin;
use super::{Backend, Workspace};
use crate::ui::dock::DockPlacement;
use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext, px, size};
use skyelab_core::{AccountsConfig, WindowLayout};

/// Opens a second window the way `windows::restore_windows` reopens one at launch: built at the saved 900×800 size,
/// its saved layout (the thread's page, the tools panel open) restored while the workspace is made.
fn relaunch<'a>(
    r: &super::manage_harness::Rig,
    thread: i64,
    cx: &'a mut VisualTestContext,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    let layout = WindowLayout {
        width: 900,
        height: 800,
        right_panel_open: true,
        right_panel_width: 420,
        view: format!("thread:{thread}"),
        ..Default::default()
    };
    let config = AccountsConfig::load(&r.f.accounts_path).expect("load");
    let backend = Backend {
        store: r.f.store.clone(),
        claude_bin: fake_bin(),
    };
    let folder = r.f.project_dir.parent().expect("parent").to_path_buf();
    let path = r.f.accounts_path.clone();
    let mut ws = None;
    // The first window goes away, as it does across a quit.
    cx.update(|window, _| window.remove_window());
    let app = &mut **cx;
    let window = app.open_window(size(px(900.), px(800.)), |window, cx| {
        let view = cx.new(|cx| {
            let mut w = Workspace::new(folder, Some(path), config, None, backend, window, cx);
            w.restore_layout(None, Some(&layout), window, cx);
            w
        });
        ws = Some(view.clone());
        crate::ui::window_root(view.into(), window, cx)
    });
    let cx = VisualTestContext::from_window(window.into(), app).into_mut();
    // A user's launch (`open`, Finder) makes the window key as it opens (#197).
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    settle_sheet(cx);
    (ws.expect("workspace built"), cx)
}

fn prompt_text(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| v.prompt.read(cx).value().to_string())
}

#[gpui::test]
fn a_relaunch_with_the_sheet_open_gives_the_sheet_the_keys(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let id = r.thread("Saved thread", cx);
    let (ws, cx) = relaunch(&r, id, cx);
    let floating = ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay());
    assert!(floating, "precondition: the tools panel reopened as a sheet");
    let view = ws
        .read_with(cx, |ws, cx| ws.open_view(id, cx))
        .expect("precondition: the saved thread reopened");

    let mut found = Vec::new();
    let inside = cx.update(|window, cx| {
        ws.read(cx)
            .dock_focus(DockPlacement::Right, window, cx)
            .is_some_and(|(_, inside)| inside)
    });
    if !inside {
        found.push("the focus isn't inside the sheet".to_owned());
    }
    if let Some(p) = stop_problem(cx) {
        found.push(format!("launch focus: {p}"));
    }
    let prompt_has_it =
        view.update_in(cx, |v, window, cx| v.prompt.read(cx).focus_handle(cx).is_focused(window));
    if prompt_has_it {
        found.push("the thread's prompt behind the scrim has the focus".into());
    }

    cx.simulate_keystrokes("x");
    cx.run_until_parked();
    if !prompt_text(&view, cx).is_empty() {
        found.push(format!("typed text reached the hidden prompt: {:?}", prompt_text(&view, cx)));
    }

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    settle_sheet(cx);
    if ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()) {
        found.push("Esc didn't close the sheet".into());
    }
    assert!(found.is_empty(), "#230:\n{}", found.join("\n"));
}
