//! Acceptance (#328): a send while the agent works steers it (T3's default) and Cmd/Ctrl-Enter queues it; queued
//! messages send now, edit and remove; a stop pauses the queue until Resume; `/clear` starts a new session.

use super::composer_queue::{Queue, SendMode, mode};

#[test]
fn queue_drains_in_order_and_steer_takes_one_out() {
    assert_eq!(mode(false, false, "hi"), SendMode::Now);
    assert_eq!(mode(false, true, "hi"), SendMode::Now);
    assert_eq!(mode(true, false, "hi"), SendMode::Queue);
    assert_eq!(mode(true, true, "hi"), SendMode::Steer);
    // A command steered into a turn would replace the task, so it waits.
    assert_eq!(mode(true, true, " /compact"), SendMode::Queue);

    let mut q = Queue::default();
    let a = q.push("a".into(), Vec::new());
    let b = q.push("b".into(), Vec::new());
    let c = q.push("c".into(), Vec::new());
    assert_eq!(q.take(b).map(|m| m.text).as_deref(), Some("b"));
    assert!(q.take(b).is_none(), "taken once");
    let first = q.pop().expect("a");
    assert_eq!(first.id, a);
    q.put_back(first);
    let order: Vec<_> = std::iter::from_fn(|| q.pop()).map(|m| m.id).collect();
    assert_eq!(order, [a, c]);
    assert!(q.is_empty());

    let (a, b) = (
        q.push("a".into(), Vec::new()),
        q.push("b".into(), Vec::new()),
    );
    assert_eq!((q.first(), q.last()), (Some(a), Some(b)));
    q.move_front(b);
    assert_eq!(
        (q.first(), q.last()),
        (Some(b), Some(a)),
        "Send now on a command"
    );
}

#[cfg(unix)]
pub(in crate::workspace) mod live {
    use super::super::thread::ThreadView;
    use super::super::threads_test::{Fixture, fixture, project_thread, setup, wait_until};
    use super::super::{Backend, Workspace};
    use gpui::{Entity, TestAppContext, VisualTestContext};
    use skyelab_core::AccountsConfig;
    use std::path::{Path, PathBuf};

    /// A `claude` that logs each stdin line to `stdin.txt` and answers each prompt with a result, two seconds
    /// late for a prompt saying "hold". A `crash-once` file makes the next start die before its init.
    pub(in crate::workspace) fn slow_fake(dir: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let bin = dir.join("slow-claude.sh");
        std::fs::write(
            &bin,
            r#"#!/bin/sh
printf '%s\n' "$*" >> args.txt
[ -f crash-once ] && { rm crash-once; exit 3; }
printf '{"type":"system","subtype":"init","session_id":"s1","model":"m"}\n'
while IFS= read -r l; do
  printf '%s\n' "$l" >> stdin.txt
  case "$l" in *'"type":"user"'*)
    case "$l" in *hold*) sleep 2 ;; esac
    printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":1,"result":"ok","session_id":"s1"}\n' ;;
  esac
done
"#,
        )
        .expect("write fake");
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        bin
    }

    pub(in crate::workspace) fn open<'a>(
        f: &Fixture,
        bin: PathBuf,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Workspace>, &'a mut VisualTestContext) {
        let config = AccountsConfig::load(&f.accounts_path).expect("load");
        let backend = Backend {
            store: f.store.clone(),
            claude_bin: bin,
        };
        let folder = f.project_dir.parent().expect("parent").to_path_buf();
        let path = f.accounts_path.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| {
            let ws = Workspace::new(folder, Some(path), config, None, backend, window, cx);
            window.focus(&ws.focus, cx);
            ws
        });
        cx.run_until_parked();
        (ws, cx)
    }

    fn type_text(thread: &Entity<ThreadView>, text: &str, keys: &str, cx: &mut VisualTestContext) {
        thread.update_in(cx, |t, window, cx| {
            t.prompt.update(cx, |p, cx| p.set_value(text, window, cx));
            t.focus_prompt(window, cx);
        });
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
    }

    /// The prompts the fake got, in order.
    pub(in crate::workspace) fn sent(f: &Fixture) -> Vec<String> {
        std::fs::read_to_string(f.project_dir.join("stdin.txt"))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .filter(|v| v["type"] == "user")
            .filter_map(|v| v["message"]["content"].as_str().map(str::to_owned))
            .collect()
    }

    const MOD: &str = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };

    fn queued(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> Vec<String> {
        thread.read_with(cx, |t, _| {
            t.composer.queue.iter().map(|q| q.text.clone()).collect()
        })
    }

    /// A thread whose first turn ("hold one") runs for two seconds.
    fn running<'a>(
        f: &Fixture,
        cx: &'a mut TestAppContext,
    ) -> (Entity<ThreadView>, &'a mut VisualTestContext) {
        setup(cx);
        let bin = slow_fake(f.project_dir.parent().expect("root"));
        let (ws, cx) = open(f, bin, cx);
        let thread = project_thread(f, &ws, cx);
        type_text(&thread, "hold one", "enter", cx);
        wait_until(cx, "the first turn to run", |cx| {
            thread.read_with(cx, |t, _| t.turn_running()) && sent(f).len() == 1
        });
        (thread, cx)
    }

    #[gpui::test]
    fn a_send_steers_by_default_and_mod_enter_queues(cx: &mut TestAppContext) {
        let f = fixture(true);
        let (thread, cx) = running(&f, cx);
        type_text(&thread, "two", &format!("{MOD}-enter"), cx);
        assert_eq!(queued(&thread, cx), ["two"], "the opposite of Steer");
        assert!(thread.read_with(cx, |t, cx| t.prompt.read(cx).value().is_empty()));
        assert_eq!(sent(&f), ["hold one"], "nothing sent yet");
        type_text(&thread, "three", "enter", cx);
        assert_eq!(queued(&thread, cx), ["two"], "Enter steered past the queue");
        // The fake reads stdin only after the held turn, so the order it logs is the order sent: the steer ahead of
        // the message queued before it, which went only once no turn was left.
        wait_until(cx, "the queue to drain after the turns", |_| {
            sent(&f).len() >= 3
        });
        assert_eq!(sent(&f), ["hold one", "three", "two"]);
        assert!(queued(&thread, cx).is_empty());
    }

    #[gpui::test]
    fn the_queue_setting_swaps_the_keys(cx: &mut TestAppContext) {
        let f = fixture(true);
        setup(cx);
        cx.update(|cx| {
            super::super::thread_extras::prefs::edit(
                |t| t.follow_up = skyelab_core::FollowUp::Queue,
                cx,
            )
            .detach()
        });
        let bin = slow_fake(f.project_dir.parent().expect("root"));
        let (ws, cx) = open(&f, bin, cx);
        let thread = project_thread(&f, &ws, cx);
        type_text(&thread, "hold one", "enter", cx);
        wait_until(cx, "the first turn to run", |cx| {
            thread.read_with(cx, |t, _| t.turn_running())
        });
        type_text(&thread, "two", "enter", cx);
        assert_eq!(queued(&thread, cx), ["two"], "Enter queues");
        type_text(&thread, "three", &format!("{MOD}-enter"), cx);
        assert_eq!(queued(&thread, cx), ["two"], "Cmd/Ctrl-Enter steers");
        wait_until(cx, "all three sent", |_| sent(&f).len() >= 3);
        assert_eq!(sent(&f), ["hold one", "three", "two"]);
    }

    #[gpui::test]
    fn the_oldest_queued_sends_now_and_alt_up_edits_the_newest(cx: &mut TestAppContext) {
        let f = fixture(true);
        let (thread, cx) = running(&f, cx);
        type_text(&thread, "a", &format!("{MOD}-enter"), cx);
        type_text(&thread, "b", &format!("{MOD}-enter"), cx);
        type_text(&thread, "c", &format!("{MOD}-enter"), cx);
        assert_eq!(queued(&thread, cx), ["a", "b", "c"]);
        // Each row's buttons say which message they act on.
        cx.run_until_parked();
        let labels: Vec<String> = crate::ui::test_support::tree(cx)
            .iter()
            .filter_map(|s| s.label().map(str::to_owned))
            .collect();
        for name in ["Send now: b", "Edit queued: c", "Remove queued: a"] {
            assert!(labels.iter().any(|l| l == name), "{name}: {labels:?}");
        }
        type_text(&thread, "", &format!("{MOD}-shift-enter"), cx);
        assert_eq!(
            queued(&thread, cx),
            ["b", "c"],
            "the oldest went into the turn"
        );
        type_text(&thread, "", "alt-up", cx);
        assert_eq!(queued(&thread, cx), ["b"]);
        let text = thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
        assert_eq!(text, "c", "the newest is back in the composer");
        // Edit keeps a draft: it goes to the stash, and the queued message takes its place.
        thread.update_in(cx, |t, window, cx| {
            let id = t.composer.queue.first().expect("b");
            t.edit_queued(id, window, cx);
        });
        let text = thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
        assert_eq!(text, "b");
        assert!(queued(&thread, cx).is_empty());
        wait_until(cx, "the draft it replaced in the stash", |cx| {
            cx.update(|_, cx| {
                super::super::composer_stash::PromptStash::rows(cx)
                    .iter()
                    .any(|r| r.snippet.as_ref() == "c")
            })
        });
        wait_until(cx, "the steer sent", |_| sent(&f).len() >= 2);
        assert_eq!(sent(&f), ["hold one", "a"]);
    }

    #[gpui::test]
    fn a_stop_pauses_the_queue_until_resume(cx: &mut TestAppContext) {
        let f = fixture(true);
        let (thread, cx) = running(&f, cx);
        type_text(&thread, "two", &format!("{MOD}-enter"), cx);
        type_text(&thread, "three", &format!("{MOD}-enter"), cx);
        thread.update_in(cx, |t, window, cx| {
            t.interrupt(&super::super::thread::Interrupt, window, cx)
        });
        wait_until(cx, "the turn to end", |cx| {
            thread.read_with(cx, |t, _| !t.turn_running())
        });
        cx.run_until_parked();
        assert_eq!(sent(&f), ["hold one"], "the stop paused what was queued");
        assert_eq!(queued(&thread, cx), ["two", "three"]);
        thread.read_with(cx, |t, _| assert!(t.composer.queue.paused));
        thread.update_in(cx, |t, window, cx| t.resume_queue(window, cx));
        // "two" went as the next turn; "three" waits for that turn to end, not folded into it.
        assert_eq!(queued(&thread, cx), ["three"]);
        wait_until(cx, "the queue to drain", |_| sent(&f).len() >= 3);
        assert_eq!(sent(&f), ["hold one", "two", "three"]);
    }

    #[gpui::test]
    fn a_draft_holds_resume_and_a_new_send_releases_the_pause(cx: &mut TestAppContext) {
        use super::super::composer_context::{ChipKind, ContextChip};
        use super::super::composer_state::SendAlternate;
        let f = fixture(true);
        let (thread, cx) = running(&f, cx);
        type_text(&thread, "two", &format!("{MOD}-enter"), cx);
        // A send while the stopped turn still winds down continues the queue, as Resume would.
        thread.update_in(cx, |t, window, cx| {
            t.interrupt(&super::super::thread::Interrupt, window, cx);
            assert!(t.turn_running() && t.composer.queue.paused);
            t.prompt
                .update(cx, |p, cx| p.set_value("three", window, cx));
            t.send_alternate(&SendAlternate, window, cx);
            assert!(!t.composer.queue.paused, "the new send released the pause");
        });
        assert_eq!(queued(&thread, cx), ["two", "three"]);
        wait_until(cx, "the queue to drain once the stopped turn ends", |_| {
            sent(&f).len() >= 3
        });
        assert_eq!(sent(&f), ["hold one", "two", "three"]);

        // Paused again with a message waiting and a draft in the composer: Resume refuses, and stays.
        type_text(&thread, "hold four", "enter", cx);
        wait_until(cx, "the fourth turn", |cx| {
            thread.read_with(cx, |t, _| t.turn_running())
        });
        type_text(&thread, "five", &format!("{MOD}-enter"), cx);
        thread.update_in(cx, |t, window, cx| {
            t.interrupt(&super::super::thread::Interrupt, window, cx)
        });
        wait_until(cx, "the turn to end", |cx| {
            thread.read_with(cx, |t, _| !t.turn_running())
        });
        thread.update_in(cx, |t, window, cx| {
            t.prompt
                .update(cx, |p, cx| p.set_value("draft", window, cx));
            t.resume_queue(window, cx);
            assert!(
                t.composer.queue.paused,
                "Resume stays while the draft blocks it"
            );
            // A chip whose marker was deleted stays only for Undo: it isn't a draft.
            t.prompt.update(cx, |p, cx| p.set_value("", window, cx));
            t.composer.contexts.push(ContextChip {
                id: 1,
                kind: ChipKind::Terminal,
                label: "Terminal".into(),
                text: "ls".into(),
                open: false,
                bound: None,
                thread: None,
                comment: String::new(),
                source: None,
                row: None,
            });
            t.resume_queue(window, cx);
            assert!(!t.composer.queue.paused);
        });
        wait_until(cx, "five sent", |_| sent(&f).len() >= 5);
        assert_eq!(sent(&f).last().map(String::as_str), Some("five"));
    }

    #[gpui::test]
    fn a_files_only_draft_takes_the_alternate_key_when_mod_enter_sends(cx: &mut TestAppContext) {
        let f = fixture(true);
        let (thread, cx) = running(&f, cx);
        cx.update(|_, cx| {
            super::super::thread_extras::prefs::edit(
                |t| t.send_shortcut = skyelab_core::SendShortcut::ModEnter,
                cx,
            )
            .detach()
        });
        cx.run_until_parked();
        thread.update_in(cx, |t, window, cx| {
            t.composer.queue.push("two".into(), Vec::new());
            let file = skyelab_agent::Attachment::new("notes.txt", b"hi".to_vec()).expect("text");
            t.composer.attachments.push(file);
            t.focus_prompt(window, cx);
        });
        // ⌘⇧↩ is the opposite follow-up for the draft (Steer's: queue it), not Send now on the oldest. The handler
        // reads Shift from the window, which a simulated keystroke doesn't set.
        cx.update(|window, cx| {
            let modifiers = gpui::Modifiers {
                shift: true,
                platform: cfg!(target_os = "macos"),
                control: !cfg!(target_os = "macos"),
                ..Default::default()
            };
            let capslock = Default::default();
            let event = gpui::ModifiersChangedEvent {
                modifiers,
                capslock,
            };
            window.dispatch_event(gpui::PlatformInput::ModifiersChanged(event), cx);
        });
        cx.simulate_keystrokes(&format!("{MOD}-shift-enter"));
        cx.run_until_parked();
        assert_eq!(
            queued(&thread, cx),
            ["two", ""],
            "the files-only draft queued behind it"
        );
        assert_eq!(sent(&f), ["hold one"]);
    }

    /// The fake's launch argument lines, in order.
    fn launches(f: &Fixture) -> Vec<String> {
        std::fs::read_to_string(f.project_dir.join("args.txt"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[gpui::test]
    fn clear_starts_a_new_session_after_a_divider(cx: &mut TestAppContext) {
        use super::super::thread_model::Item;
        let f = fixture(true);
        let (thread, cx) = running(&f, cx);
        // Sent while the turn runs, it waits like any command, then ends the session.
        type_text(&thread, "/clear", "enter", cx);
        assert_eq!(queued(&thread, cx), ["/clear"]);
        wait_until(cx, "the session cleared", |cx| {
            thread.read_with(cx, |t, _| {
                t.session.is_none()
                    && t.items
                        .iter()
                        .any(|i| matches!(i, Item::Divider(skyelab_agent::Divider::NewSession)))
            })
        });
        assert_eq!(sent(&f), ["hold one"], "/clear never reaches the agent");
        // The first start after it dies before the agent reports a session; the old one still mustn't come back.
        std::fs::write(f.project_dir.join("crash-once"), "").expect("crash marker");
        type_text(&thread, "dies", "enter", cx);
        wait_until(cx, "the failed start", |cx| {
            // The exit is watched on a timer, which runs on the test clock.
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(1));
            launches(&f).len() >= 2 && thread.read_with(cx, |t, _| t.session.is_none())
        });
        type_text(&thread, "fresh", "enter", cx);
        wait_until(cx, "a third launch", |_| launches(&f).len() >= 3);
        assert!(
            launches(&f).iter().all(|a| !a.contains("--resume")),
            "the new session starts fresh: {:?}",
            launches(&f)
        );
        wait_until(cx, "the prompt sent", |_| sent(&f).len() >= 2);
        assert_eq!(sent(&f), ["hold one", "fresh"]);
    }
}
