//! Own UI kit, stage 6b (.agent/plans/2026-11-29-own-ui-kit-text-areas-6b.md), criterion 9: the text areas on our
//! field keep their rows, size and Enter rules: the commit message, the PR body, a diff comment draft, the issue
//! comment and the remote prompt (the scheduled prompt has its own test beside its page).

use super::changes::ChangesView;
use super::changes_model::{ChangedFile, Changes, LineKind, Row};
use super::publish_test::thread_and_changes;
use super::thread::ThreadView;
use super::thread_extras::prefs;
use super::worktree_thread_test::fixture;
use crate::environment::RemoteEnv;
use crate::ui::{Size, TextInput};
use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};
use skyelab_core::SendShortcut;
use skyelab_daemon::testing::{NODE_NAME, ca};
use std::path::PathBuf;

const MOD_ENTER: &str = if cfg!(target_os = "macos") {
    "cmd-enter"
} else {
    "ctrl-enter"
};

fn focus(input: &Entity<TextInput>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let f = input.focus_handle(cx);
        window.focus(&f, cx);
    });
    cx.run_until_parked();
}

fn value(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    input.read_with(cx, |i, _| i.value().to_string())
}

/// Its auto-grow rows and the size its `TextField` drew it at.
fn shape(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> ((usize, usize), Size) {
    cx.run_until_parked();
    input.read_with(cx, |i, _| (i.rows(), i.drawn_size()))
}

/// Past its maximum, typing at the end keeps the caret inside the field.
fn caret_stays_in(input: &Entity<TextInput>, max: usize, cx: &mut VisualTestContext) {
    focus(input, cx);
    for _ in 0..max + 2 {
        cx.simulate_keystrokes("shift-enter z");
    }
    let (text, caret) = input.read_with(cx, |i, _| (i.text_bounds(), i.caret_bounds()));
    let (text, caret) = (text.expect("drawn"), caret.expect("a caret"));
    assert!(
        text.contains(&caret.origin) && text.contains(&caret.bottom_left()),
        "caret {caret:?} inside {text:?}"
    );
}

/// Past its maximum its text box is `max / min` times as tall as when empty (to a device pixel), the caret still in
/// view; it is left empty.
fn grows_between(input: &Entity<TextInput>, (min, max): (usize, usize), cx: &mut VisualTestContext) {
    let tall = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        input.read_with(cx, |i, _| i.text_bounds().expect("drawn").size.height)
    };
    input.update_in(cx, |i, window, cx| i.set_value("", window, cx));
    let row = tall(cx) / min as f32;
    caret_stays_in(input, max, cx);
    let full = tall(cx);
    let want = row * max as f32;
    assert!((full - want).abs() <= gpui::px(1.), "past the maximum: {full:?}, {max} rows of {row:?}");
    input.update_in(cx, |i, window, cx| i.set_value("", window, cx));
}

#[gpui::test]
fn the_commit_message_and_pr_body_take_lines(cx: &mut TestAppContext) {
    let f = fixture();
    // A change to commit: a clean tree shows no message field (#260).
    std::fs::write(f.project.join("new.txt"), "hi\n").expect("write");
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    let head = || skyelab_git::rev_parse(&f.project, "HEAD").expect("head");
    let before = head();
    let message = changes.read_with(cx, |c, _| c.commit_message.clone());
    assert_eq!(shape(&message, cx), ((1, 6), Size::Sm));
    focus(&message, cx);
    cx.simulate_keystrokes("f i x enter b o d y");
    assert_eq!(value(&message, cx), "fix\nbody");
    assert_eq!(head(), before, "Enter adds a line; nothing is committed");
    grows_between(&message, (1, 6), cx);

    changes.update(cx, |c, cx| {
        c.pr_form = true;
        cx.notify();
    });
    let body = changes.read_with(cx, |c, _| c.pr_body.clone());
    assert_eq!(shape(&body, cx), ((2, 6), Size::Sm));
    focus(&body, cx);
    cx.simulate_keystrokes("a enter b");
    assert_eq!(value(&body, cx), "a\nb");
    grows_between(&body, (2, 6), cx);
}

fn diff() -> Changes {
    let line = |new, text: &str| Row::Line {
        old: None,
        new: Some(new),
        kind: LineKind::Added,
        text: text.into(),
    };
    Changes {
        files: vec![ChangedFile {
            path: PathBuf::from("src/a.rs"),
            old_path: None,
            kind: skyelab_git::ChangeKind::Modified,
            binary: false,
            first_row: 0,
        }],
        rows: vec![
            Row::File(0),
            Row::Hunk("@@ -0,0 +1,3 @@".into()),
            line(1, "one"),
            line(2, "two"),
            line(3, "three"),
        ],
        ..Default::default()
    }
}

#[gpui::test]
fn a_diff_comment_takes_lines_and_cmd_enter_keeps_it(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = super::worktree_thread_test::open_thread(&f, cx);
    let dir = f.project.clone();
    let (view, cx) = cx.add_window_view(|window, cx| {
        ChangesView::new(dir, None, "app".into(), Some(&thread), window, cx)
    });
    cx.run_until_parked();
    view.update(cx, |v, cx| {
        v.set_loaded(diff());
        cx.notify();
    });
    view.update_in(cx, |v, window, cx| v.open_draft(2, 3, window, cx));
    cx.run_until_parked();
    let input = view.read_with(cx, |v, _| v.draft.as_ref().expect("a draft").input.clone());
    assert_eq!(shape(&input, cx), ((2, 6), Size::Sm));
    cx.simulate_keystrokes("a enter b");
    assert_eq!(value(&input, cx), "a\nb");
    assert!(
        view.read_with(cx, |v, _| v.draft.is_some()),
        "Enter keeps the draft open"
    );
    cx.simulate_keystrokes(MOD_ENTER);
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |v, _| v.draft.is_none()),
        "Cmd/Ctrl-Enter kept it"
    );
    let notes = thread.read_with(cx, |t, _| {
        t.composer
            .review
            .items
            .iter()
            .map(|c| c.note.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(notes, ["a\nb"]);

    view.update_in(cx, |v, window, cx| v.open_draft(4, 4, window, cx));
    cx.run_until_parked();
    let input = view.read_with(cx, |v, _| v.draft.as_ref().expect("a draft").input.clone());
    grows_between(&input, (2, 6), cx);
    cx.simulate_keystrokes("x escape");
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |v, _| v.draft.is_none()),
        "Escape drops it"
    );
}

#[gpui::test]
fn the_issue_comment_turns_comment_on_and_rests_while_busy(cx: &mut TestAppContext) {
    // The Issues page's rig: its window has the dialog layer.
    let (_rig, cx) = super::manage_harness::rig(cx);
    let target = super::issue_actions::Target {
        url: "https://github.com/acme/demo/issues/31".into(),
        number: 31,
        title: "Crash".into(),
        closed: false,
        dir: std::env::temp_dir(),
        account: "acme".into(),
        config: Default::default(),
    };
    let dialog = cx.update(|window, cx| super::issue_actions::open(target, |_, _| {}, window, cx));
    cx.run_until_parked();
    let body = dialog.read_with(cx, |d, _| d.body.clone());
    assert_eq!(shape(&body, cx), ((3, 8), Size::Sm));
    grows_between(&body, (3, 8), cx);
    let comment_disabled = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, _| {
            crate::ui::test_support::snapshots(window)
                .into_iter()
                .find(|s| s.label() == Some("Comment"))
                .and_then(|s| s.disabled())
        })
    };
    assert_eq!(comment_disabled(cx), Some(true), "nothing typed");
    focus(&body, cx);
    cx.simulate_keystrokes("x");
    assert_ne!(
        comment_disabled(cx),
        Some(true),
        "a letter turns Comment on"
    );

    dialog.update(cx, |d, cx| {
        d.busy = true;
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.blur(cx));
    let at = body.read_with(cx, |i, _| i.text_bounds()).expect("drawn").center();
    cx.simulate_click(at, gpui::Modifiers::none());
    let focused = cx.update(|window, cx| body.focus_handle(cx).is_focused(window));
    assert!(!focused, "a busy dialog's field takes no focus from a click");
    cx.simulate_keystrokes("y");
    assert_eq!(value(&body, cx), "x");
}

/// A remote thread view whose machine isn't connected: a send says so and keeps the text.
fn remote(cx: &mut TestAppContext) -> (Entity<ThreadView>, &mut VisualTestContext) {
    super::env_harness::setup(cx);
    cx.add_window_view(|window, cx| {
        let client = skyelab_client::Client::connect(
            NODE_NAME,
            skyelab_client::testing::options(9, ca().root()),
        )
        .expect("client thread");
        let env = cx.new(|cx| RemoteEnv::new(NODE_NAME.into(), client, None, cx));
        ThreadView::remote(env, 1, Some((1, "remote".into())), super::threads_test::test_backend(), window, cx)
    })
}

/// Presses `keys` in the remote prompt and says whether a send was tried (the "Not connected" error).
fn remote_press(
    view: &Entity<ThreadView>,
    keys: &str,
    cx: &mut VisualTestContext,
) -> (String, bool) {
    view.update(cx, |v, cx| {
        v.error = None;
        cx.notify();
    });
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
    view.read_with(cx, |v, cx| {
        (v.prompt.read(cx).value().to_string(), v.error.is_some())
    })
}

#[gpui::test]
fn the_remote_prompt_follows_the_send_shortcut(cx: &mut TestAppContext) {
    for shortcut in [
        SendShortcut::Enter,
        SendShortcut::ModEnterMultiline,
        SendShortcut::ModEnter,
    ] {
        let (view, cx) = remote(cx);
        cx.update(|_, cx| prefs::edit(move |t| t.send_shortcut = shortcut, cx))
            .detach();
        cx.run_until_parked();
        let prompt = view.read_with(cx, |v, _| v.prompt.clone());
        assert_eq!(shape(&prompt, cx), ((2, 10), Size::Md));
        focus(&prompt, cx);
        let enter_sends_one_line = shortcut != SendShortcut::ModEnter;
        assert_eq!(
            remote_press(&view, "h i enter", cx),
            if enter_sends_one_line {
                ("hi".to_owned(), true)
            } else {
                ("hi\n".to_owned(), false)
            },
            "{shortcut:?}: Enter on one line"
        );
        prompt.update_in(cx, |p, window, cx| p.set_value("a", window, cx));
        assert_eq!(
            remote_press(&view, "shift-enter", cx),
            ("a\n".to_owned(), false),
            "{shortcut:?}: Shift-Enter adds a line"
        );
        assert_eq!(
            remote_press(&view, "b enter", cx),
            if shortcut == SendShortcut::Enter {
                ("a\nb".to_owned(), true)
            } else {
                ("a\nb\n".to_owned(), false)
            },
            "{shortcut:?}: Enter on two lines"
        );
        let (text, sent) = remote_press(&view, MOD_ENTER, cx);
        assert!(sent, "{shortcut:?}: Cmd/Ctrl-Enter sends");
        assert!(!text.ends_with("\n\n"), "{shortcut:?}: it typed no line");
    }
    let (view, cx) = remote(cx);
    let prompt = view.read_with(cx, |v, _| v.prompt.clone());
    grows_between(&prompt, (2, 10), cx);
}
