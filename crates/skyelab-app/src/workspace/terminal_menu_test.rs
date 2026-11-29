//! The terminal's right-click menu, as a user and an accessibility client reach it.

use crate::ui;
use gpui::{
    AppContext as _, ClipboardItem, Entity, Focusable as _, Modifiers, MouseButton, Role,
    TestAppContext, VisualTestContext, point, px,
};
use crate::ui::test_support::{ElementSnapshot, snapshots};
use skyelab_terminal::{SpawnOptions, Terminal, TerminalView};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

fn open<'a>(
    script: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<TerminalView>, &'a mut VisualTestContext) {
    cx.executor().allow_parking();
    ui::test_support::setup(cx);
    cx.update(skyelab_terminal::init);
    let (term, rx) = Terminal::spawn(SpawnOptions {
        cwd: std::env::temp_dir(),
        command: Some(("/bin/sh".into(), vec!["-c".into(), script.into()])),
        env: HashMap::new(),
        cols: 80,
        lines: 24,
    })
    .expect("spawn");
    let made = Rc::new(RefCell::new(None));
    let slot = made.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| TerminalView::new(term, rx, cx));
        *slot.borrow_mut() = Some(view.clone());
        ui::window_root(view.into(), window, cx)
    });
    let view = made
        .borrow()
        .clone()
        .expect("the window built the terminal");
    vcx.update(|window, cx| view.read(cx).focus_handle(cx).focus(window, cx));
    vcx.run_until_parked();
    (view, vcx)
}

fn wait(vcx: &mut VisualTestContext, what: &str, done: impl Fn(&mut VisualTestContext) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        vcx.run_until_parked();
        if done(vcx) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn text(view: &Entity<TerminalView>, vcx: &mut VisualTestContext) -> String {
    view.read_with(vcx, |v, _| v.terminal().text())
}

fn tree(vcx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    vcx.update(|window, _| snapshots(window))
}

fn row(vcx: &mut VisualTestContext, label: &str) -> ElementSnapshot {
    tree(vcx)
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .unwrap_or_else(|| panic!("a visible row named {label}"))
}

fn menus(vcx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    tree(vcx)
        .into_iter()
        .filter(|s| s.role() == Some(Role::Menu) && s.visible())
        .collect()
}

fn right_click(vcx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    vcx.run_until_parked();
}

fn focused(view: &Entity<TerminalView>, vcx: &mut VisualTestContext) -> bool {
    vcx.update(|window, cx| view.read(cx).focus_handle(cx).is_focused(window))
}

#[gpui::test]
fn a_right_click_opens_a_named_menu_at_the_pointer(cx: &mut TestAppContext) {
    let (view, vcx) = open("cat", cx);
    let at = point(px(120.), px(60.));
    right_click(vcx, at);
    let open = menus(vcx);
    assert_eq!(open.len(), 1, "one menu opens");
    let b = open[0].bounds();
    assert!(
        (b.origin.x - at.x).abs() <= px(1.) && (b.origin.y - at.y).abs() <= px(1.),
        "the menu opens at the pointer: {b:?}"
    );
    for name in ["Copy", "Paste", "Add to prompt"] {
        assert_eq!(
            row(vcx, name).role(),
            Some(Role::MenuItem),
            "{name} is a menu item"
        );
    }
    assert_eq!(row(vcx, "Copy").disabled(), Some(true), "nothing selected");
    assert_eq!(row(vcx, "Add to prompt").disabled(), Some(true));
    assert_ne!(row(vcx, "Paste").disabled(), Some(true));
    vcx.simulate_keystrokes("escape");
    vcx.run_until_parked();
    assert!(menus(vcx).is_empty(), "Escape closes it");
    assert!(focused(&view, vcx), "focus is back on the terminal");

    right_click(vcx, at);
    vcx.simulate_click(point(px(300.), px(200.)), Modifiers::none());
    vcx.run_until_parked();
    assert!(menus(vcx).is_empty(), "a press outside closes it");
    let there = point(px(200.), px(100.));
    right_click(vcx, there);
    let open = menus(vcx);
    assert_eq!(open.len(), 1);
    assert!(
        (open[0].bounds().origin.x - there.x).abs() <= px(1.),
        "it opens at the new point"
    );
}

#[gpui::test]
fn paste_from_the_menu_reaches_the_program(cx: &mut TestAppContext) {
    // No echo, and the program prints what it read in capitals: only bytes it received can match.
    let (view, vcx) = open(
        "stty -echo -icanon; printf ready; head -c 11 | tr a-z A-Z; sleep 30",
        cx,
    );
    wait(vcx, "the program is reading", |vcx| {
        text(&view, vcx).contains("ready")
    });
    vcx.write_to_clipboard(ClipboardItem::new_string("menu-pasted".into()));
    right_click(vcx, point(px(120.), px(60.)));
    assert_eq!(row(vcx, "Copy").disabled(), Some(true));
    vcx.simulate_keystrokes("down enter");
    vcx.run_until_parked();
    assert!(menus(vcx).is_empty(), "a pick closes the menu");
    wait(vcx, "the program read the pasted text", |vcx| {
        text(&view, vcx).contains("MENU-PASTED")
    });
    assert!(focused(&view, vcx), "focus is back on the terminal");
}

#[gpui::test]
fn a_program_that_reads_the_mouse_gets_the_right_click_instead(cx: &mut TestAppContext) {
    let (view, vcx) = open(r"printf '\033[?1000hready'; sleep 30", cx);
    wait(vcx, "mouse reporting on", |vcx| {
        text(&view, vcx).contains("ready")
    });
    right_click(vcx, point(px(120.), px(60.)));
    assert!(
        menus(vcx).is_empty(),
        "no menu while the program reads the mouse"
    );
}
