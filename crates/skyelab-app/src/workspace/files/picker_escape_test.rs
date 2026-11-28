//! Own UI kit, stage 4b (.agent/plans/2026-11-29-own-ui-kit-command-list.md), criterion 5: Escape closes the file
//! picker at once, even with a typed query (as T3 and our palette; gpui-component cleared the query first), and typing
//! after a Down puts the highlight back on the best match.

use super::super::worktree_thread_test::{fixture, wait_until};
use super::picker_test::{open_in_root, open_picker};
use gpui::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

#[gpui::test]
fn picker_escape_closes_at_once(cx: &mut TestAppContext) {
    let f = fixture();
    std::fs::write(f.project.join("notes.md"), "x\n").expect("write");
    let (_ws, cx) = open_in_root(&f, cx);
    let picked = Rc::new(RefCell::new(Vec::new()));
    let picker = open_picker(f.project.clone(), &picked, cx);
    cx.simulate_keystrokes("n o t e s");
    wait_until(cx, "ranked", |cx| {
        picker.read_with(cx, |p, _| p.shown.len()) == 1
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        !cx.update(crate::ui::has_active_dialog),
        "one Escape closes the picker, query or not"
    );
    assert!(picked.borrow().is_empty(), "nothing was picked");
}

/// Typing after a Down puts the highlight back on the best match, so Enter picks it.
#[gpui::test]
fn picker_typing_resets_the_highlight(cx: &mut TestAppContext) {
    let f = fixture();
    std::fs::write(f.project.join("notes.md"), "x\n").expect("write");
    std::fs::write(f.project.join("notes-old.md"), "x\n").expect("write");
    let (_ws, cx) = open_in_root(&f, cx);
    let picked = Rc::new(RefCell::new(Vec::new()));
    let picker = open_picker(f.project.clone(), &picked, cx);
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    cx.simulate_keystrokes("n o t e s");
    wait_until(cx, "ranked", |cx| {
        picker.read_with(cx, |p, _| p.shown.first().map(|&i| p.files[i].clone()))
            == Some("notes.md".into())
    });
    assert!(
        picker.read_with(cx, |p, _| p.shown.len()) >= 2,
        "two matches, so a kept highlight would pick the second"
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        *picked.borrow(),
        [(std::path::PathBuf::from("notes.md"), false)]
    );
}
