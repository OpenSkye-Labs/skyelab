//! The composer on our own text field (own UI kit, stage 6c-2): what its swap from gpui-component must keep, driven
//! through the real composer. A stash restored under another account still refuses chips bound to the first one
//! (lesson 86); a menu pick over a chip takes the chip whole and undoes back to it; a long paste is never cut (the
//! field caps a typed paste at 64 KiB, so the composer puts long text in itself); and Undo keeps working after the
//! prompt moves to another window.

use super::composer_context::ChipKind;
use super::composer_review_test::view_with;
use super::composer_stash::StashPrompt;
use super::multi_window_test::{in_window, seed};
use super::thread::ThreadView;
use super::threads_test::{
    fixture, open_workspace, project_thread, setup, test_backend, wait_until,
};
use super::*;
use gpui::{AppContext as _, ClipboardItem, Entity, Keystroke, TestAppContext, VisualTestContext};
use skyelab_core::Binding;

const UNDO: &str = if cfg!(target_os = "macos") {
    "cmd-z"
} else {
    "ctrl-z"
};
const PASTE: &str = if cfg!(target_os = "macos") {
    "cmd-v"
} else {
    "ctrl-v"
};

/// The prompt's text and its chips' (range, text).
fn prompt(
    t: &Entity<ThreadView>,
    cx: &mut VisualTestContext,
) -> (String, Vec<(std::ops::Range<usize>, String)>) {
    t.read_with(cx, |t, cx| {
        let p = t.prompt.read(cx);
        let chips = p
            .tokens()
            .iter()
            .map(|s| (s.range(), s.token().text().to_string()));
        (p.value().to_string(), chips.collect())
    })
}

/// About 94 KiB of lines (under the prompt limit): past the field's 64 KiB paste cap and the composer's long-paste line count.
fn big() -> String {
    (0..4000)
        .map(|i| format!("line {i:05} of the paste\n"))
        .collect()
}

#[gpui::test]
fn a_stash_restored_under_another_account_refuses_its_bound_chips(cx: &mut TestAppContext) {
    let (home, dir, mut config, acme, cx) = view_with(cx, None);
    let root = std::fs::canonicalize(home.path()).expect("canonicalize");
    let other = root.join("other");
    std::fs::create_dir_all(&other).expect("dir");
    config
        .add_binding(Binding::new(other.clone(), "beta".into()))
        .expect("bind beta");
    let store = acme.read_with(cx, |t, _| t.backend.store.clone());
    let project = (store.lock().expect("lock"))
        .create_project("other", &other)
        .expect("project");

    acme.update_in(cx, |t, window, cx| {
        t.set_prompt("see @README.md now", window, cx);
        let bound = Some(("acme".to_owned(), dir.clone()));
        assert!(t.push_context(
            ChipKind::Thread,
            "Acme thread".into(),
            "ACME_THREAD".into(),
            bound,
            cx
        ));
        t.push_context(ChipKind::Quote, "quote".into(), "A_QUOTE".into(), None, cx);
        t.stash_prompt(&StashPrompt, window, cx);
    });
    let stored = || {
        (store.lock().expect("lock"))
            .drafts_with_prefix("stash:")
            .expect("list")
    };
    wait_until(cx, "stashed", |_| stored().len() == 1);
    let owner = stored()[0].owner.clone();

    let mut backend = test_backend();
    backend.store = store.clone();
    let beta = cx
        .update(|window, app| app.new(|cx| ThreadView::new(&project, config, backend, window, cx)));
    cx.run_until_parked();
    beta.update_in(cx, |t, window, cx| t.restore_stash(owner, window, cx));
    wait_until(cx, "restored", |_| stored().is_empty());
    cx.run_until_parked();
    assert_eq!(
        prompt(&beta, cx),
        (
            "see @README.md now".into(),
            vec![(4..14, "@README.md".into())]
        ),
        "the text comes back with its mention as a chip"
    );
    let (sent, notice) = beta.read_with(cx, |t, _| {
        (t.with_contexts("go", false), t.composer.notice.clone())
    });
    assert!(
        sent.contains("A_QUOTE"),
        "the unbound quote comes back: {sent:?}"
    );
    assert!(
        !sent.contains("ACME_THREAD"),
        "FOREIGN_CHIP_RESTORED: {sent:?}"
    );
    assert_eq!(
        notice.as_deref(),
        Some("1 chip(s) left out: they were picked under another account.")
    );
}

#[cfg(unix)] // the file menu lists the folder through git
#[gpui::test]
fn a_menu_pick_typed_against_a_chip_keeps_the_chip(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    std::fs::write(f.project_dir.join("b.rs"), "").expect("write");
    git(&f.project_dir, &["init", "-q", "-b", "main"]);
    git(&f.project_dir, &["add", "."]);
    git(&f.project_dir, &["commit", "-q", "-m", "init"]);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input("x @a.rs ");
    // A letter typed right after a chip opens no menu: the word starts at the chip.
    cx.simulate_keystrokes("backspace y");
    cx.run_until_parked();
    assert!(
        thread.read_with(cx, |t, _| t.composer.menu.is_none()),
        "no menu over a chip"
    );
    cx.simulate_keystrokes("backspace");
    // The caret goes to just before the chip, and a mention is typed there: its menu ends at the chip's start.
    thread.update(cx, |t, cx| {
        t.prompt.update(cx, |p, cx| p.set_selected_range(2..2, cx))
    });
    cx.simulate_input("@b");
    assert_eq!(
        prompt(&thread, cx),
        ("x @b@a.rs".into(), vec![(4..9, "@a.rs".into())])
    );
    wait_until(cx, "the file menu before the chip", |cx| {
        thread.read_with(cx, |t, _| {
            t.composer
                .menu
                .as_ref()
                .is_some_and(|m| m.items.is_some() && m.start == 2)
        })
    });
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(
        prompt(&thread, cx),
        (
            "x @b.rs @a.rs".into(),
            vec![(2..7, "@b.rs".into()), (8..13, "@a.rs".into())]
        ),
        "CHIP_EATEN_BY_PICK"
    );
    cx.simulate_keystrokes(UNDO);
    cx.run_until_parked();
    assert_eq!(
        prompt(&thread, cx),
        ("x @b@a.rs".into(), vec![(4..9, "@a.rs".into())]),
        "undo gives back the typed word and the chip"
    );
}

#[gpui::test]
fn a_long_paste_is_never_cut(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    let big = big();
    assert!(big.len() > 90 * 1024 && big.len() < skyelab_core::prompt::MAX_PROMPT_CHARS);

    // With room, it is attached; Paste as text puts all of it back.
    cx.write_to_clipboard(ClipboardItem::new_string(big.clone()));
    cx.simulate_keystrokes(PASTE);
    cx.run_until_parked();
    assert_eq!(
        prompt(&thread, cx).0,
        "",
        "a long paste is attached, not typed"
    );
    thread.update_in(cx, |t, window, cx| t.paste_as_text(window, cx));
    cx.run_until_parked();
    assert_eq!(prompt(&thread, cx).0.len(), big.len(), "PASTE_AS_TEXT_CUT");

    // With no room for another file, it goes into the prompt whole.
    thread.update_in(cx, |t, window, cx| {
        t.set_prompt("", window, cx);
        let file = skyelab_agent::Attachment::new("f.txt", b"x".to_vec()).expect("file");
        t.composer.attachments = vec![file; skyelab_agent::MAX_ATTACHMENTS];
        t.focus_prompt(window, cx);
    });
    cx.write_to_clipboard(ClipboardItem::new_string(big.clone()));
    cx.simulate_keystrokes(PASTE);
    cx.run_until_parked();
    let (text, _) = prompt(&thread, cx);
    assert_eq!(text.len(), big.len(), "LONG_PASTE_CUT");
    assert_eq!(text, big);
}

#[gpui::test]
fn undo_keeps_working_after_the_prompt_moves_to_another_window(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let id = seed(&f.store, &f.project_dir);
    let (a, cx) = open_workspace(&f, cx);
    let a_window = a.read_with(cx, |ws, _| ws.window_handle);
    cx.dispatch_action(NewWindow);
    cx.run_until_parked();
    let b_window = cx.update(|_, cx| window_handles(cx))[1];
    let b = cx.update(|_, cx| windows::workspaces(cx)[1].clone());
    in_window(a_window, &a, cx, |ws, window, cx| {
        ws.open_thread(&OpenThread { id }, window, cx)
    });
    cx.run_until_parked();
    let view = cx
        .update(|_, cx| a.read(cx).open_view(id, cx))
        .expect("open in A");
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input("one");
    cx.simulate_keystrokes("left right"); // a caret move ends the typing step
    cx.simulate_input(" two");

    in_window(b_window, &b, cx, |ws, window, cx| {
        ws.open_thread(&OpenThread { id }, window, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| view.read(cx).window),
        b_window,
        "B took the prompt"
    );
    assert_eq!(key(&view, b_window, UNDO, cx), "one", "UNDO_LOST_ON_MOVE");
    let redo = if cfg!(target_os = "macos") {
        "cmd-shift-z"
    } else {
        "ctrl-shift-z"
    };
    assert_eq!(key(&view, b_window, redo, cx), "one two");
}

/// Presses `k` in window `b` with the prompt focused there; the prompt's text after it.
fn key(
    view: &Entity<ThreadView>,
    b: gpui::AnyWindowHandle,
    k: &'static str,
    cx: &mut VisualTestContext,
) -> String {
    let prompt = view.read_with(cx, |t, _| t.prompt.clone());
    let k = Keystroke::parse(k).expect("key");
    cx.update(|_, cx| {
        b.update(cx, |_, window, cx| {
            prompt.update(cx, |p, cx| p.focus(window, cx));
            window.dispatch_keystroke(k, cx);
        })
        .expect("B open")
    });
    cx.run_until_parked();
    view.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string())
}

#[cfg(unix)]
fn git(dir: &std::path::Path, args: &[&str]) {
    let mut cmd = std::process::Command::new("git");
    cmd.arg("-C").arg(dir);
    cmd.args([
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@e",
        "-c",
        "commit.gpgsign=false",
    ]);
    let out = skyelab_core::process::output(cmd.args(args), None).expect("git");
    assert!(out.status.success(), "git {args:?}");
}

/// A read-only thread's prompt was never disabled (gpui-component's element overwrote `set_disabled` every frame), so
/// it stays editable on ours; what keeps the thread read-only is the send path refusing.
#[gpui::test]
fn a_read_only_thread_takes_typing_but_sends_nothing(cx: &mut TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    view.update_in(cx, |t, window, cx| {
        t.read_only = true;
        t.focus_prompt(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_input("hi");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let started = view.read_with(cx, |t, _| t.session.is_some() || t.thread.is_some());
    assert!(!started, "READ_ONLY_SENT");
    assert_eq!(prompt(&view, cx).0, "hi", "the typed text stays");
}

#[gpui::test]
fn a_docked_hint_does_not_stick_after_the_prompt_moves(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let id = seed(&f.store, &f.project_dir);
    let (a, cx) = open_workspace(&f, cx);
    let a_window = a.read_with(cx, |ws, _| ws.window_handle);
    cx.dispatch_action(NewWindow);
    cx.run_until_parked();
    let b = cx.update(|_, cx| windows::workspaces(cx)[1].clone());
    let b_window = b.read_with(cx, |ws, _| ws.window_handle);
    in_window(a_window, &a, cx, |ws, window, cx| {
        ws.open_thread(&OpenThread { id }, window, cx)
    });
    cx.run_until_parked();
    let view = cx
        .update(|_, cx| a.read(cx).open_view(id, cx))
        .expect("open in A");
    // A question was docked when A last drew the prompt and went away unseen; B takes the prompt before any draw.
    let pick = super::ask_dock::PICK_HINT;
    in_window(b_window, &b, cx, |ws, window, cx| {
        view.update(cx, |t, cx| {
            t.composer.dock_placeholder = Some(pick);
            t.prompt
                .update(cx, |p, cx| p.set_placeholder(pick, window, cx));
        });
        ws.open_thread(&OpenThread { id }, window, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| view.read(cx).window),
        b_window,
        "B took the prompt"
    );
    let shown = view.read_with(cx, |t, cx| t.prompt.read(cx).placeholder_text());
    assert_eq!(
        shown.as_ref(),
        super::thread::PLACEHOLDER,
        "STALE_DOCK_HINT"
    );
}

#[gpui::test]
fn a_paste_no_prompt_could_send_goes_nowhere(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    thread.update_in(cx, |t, window, cx| {
        let file = skyelab_agent::Attachment::new("f.txt", b"x".to_vec()).expect("file");
        t.composer.attachments = vec![file; skyelab_agent::MAX_ATTACHMENTS];
        t.focus_prompt(window, cx);
    });
    let huge = "y".repeat(skyelab_core::prompt::MAX_PROMPT_CHARS + 10);
    cx.write_to_clipboard(ClipboardItem::new_string(huge));
    cx.simulate_keystrokes(PASTE);
    cx.run_until_parked();
    assert_eq!(prompt(&thread, cx).0, "", "HUGE_PASTE_INSERTED");
    let notice = thread.read_with(cx, |t, _| t.composer.notice.clone());
    assert!(
        notice
            .as_deref()
            .is_some_and(|n| n.starts_with("Prompt is 10 characters over")),
        "{notice:?}"
    );
}
