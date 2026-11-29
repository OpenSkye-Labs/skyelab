//! Acceptance tests for the dogfood thread-control bugs: titles (#34), the interrupted mark (#35), the agent's palette
//! commands (#44) and the new-terminal key mid-turn (#48).

use super::threads_test::{fixture, open_workspace, project_thread, setup, type_and_send, wait_done};
use crate::palette::OPEN_PALETTE_KEY;
use gpui::{TestAppContext, VisualTestContext};

/// The rows the open palette lists for `query`, typed after opening it with its key from what has focus now.
fn palette_rows(query: &str, cx: &mut VisualTestContext) -> Vec<String> {
    cx.simulate_keystrokes(OPEN_PALETTE_KEY);
    cx.run_until_parked();
    cx.simulate_input(query);
    cx.run_until_parked();
    let rows = cx
        .update(|_, cx| crate::palette::shown(cx))
        .expect("the palette opened")
        .rows
        .into_iter()
        .map(|(_, title, _)| title)
        .collect();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    rows
}

/// #44: the shown thread's agent commands are in the palette wherever focus is (a terminal, the sidebar), as T3's
/// palette lists the active thread's actions, and choosing Stop Agent stops that thread's agent.
#[gpui::test]
fn the_palette_offers_stop_and_restart_for_the_shown_thread(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    // From the composer, as before.
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    let rows = palette_rows("stop", cx);
    assert_eq!(rows.first().map(String::as_str), Some("Stop Agent"), "{rows:?}");
    // Focus outside the thread (the live repro was a terminal tab).
    let away = |cx: &mut VisualTestContext| {
        ws.update_in(cx, |ws, window, cx| ws.focus.focus(window, cx))
    };
    away(cx);
    let rows = palette_rows("restart", cx);
    assert_eq!(rows.first().map(String::as_str), Some("Restart Agent Session"), "{rows:?}");
    away(cx);
    let rows = palette_rows("stop", cx);
    assert_eq!(rows.first().map(String::as_str), Some("Stop Agent"), "{rows:?}");
    assert_eq!(
        rows.iter().filter(|r| *r == "Stop Agent").count(),
        1,
        "listed once: {rows:?}"
    );
    away(cx);
    cx.simulate_keystrokes(OPEN_PALETTE_KEY);
    cx.run_until_parked();
    cx.simulate_input("stop agent");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    super::threads_test::wait_until(cx, "the agent stopped", |cx| {
        thread.read_with(cx, |t, _| t.session.is_none())
    });
}

/// #48: ⌥⌘T (the New terminal button's key) opens a terminal while a turn runs with the composer focused.
#[gpui::test]
fn the_new_terminal_key_works_mid_turn_from_the_composer(cx: &mut TestAppContext) {
    use super::thread_model::Item;
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    // The fake's hang waits for the next stdin line, which the first turn's startup would send.
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    send(&thread, "hang", cx);
    super::threads_test::wait_until(cx, "the turn running", |cx| {
        thread.read_with(cx, |t, _| t.turn_running())
    });
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    let before = ws.read_with(cx, |ws, _| ws.terminals.len());
    cx.simulate_keystrokes(super::NEW_TERMINAL_KEY);
    cx.run_until_parked();
    super::threads_test::wait_until(cx, "a new terminal", |cx| {
        ws.read_with(cx, |ws, _| ws.terminals.len() == before + 1)
    });
    assert!(
        thread.read_with(cx, |t, _| t.turn_running()
            && t.items.iter().filter(|i| matches!(i, Item::Done { .. })).count() == 1),
        "the turn still runs"
    );
}

fn alive(pid: i64) -> bool {
    std::process::Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .status()
        .expect("kill runs")
        .success()
}

/// Types `prompt` into the thread's composer and sends it.
fn send(thread: &gpui::Entity<super::thread::ThreadView>, prompt: &str, cx: &mut VisualTestContext) {
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input(prompt);
    cx.simulate_keystrokes(if cfg!(target_os = "macos") { "cmd-enter" } else { "ctrl-enter" });
    cx.run_until_parked();
}

/// #35: a turn interrupted while its reply streamed marks the reply "(interrupted)" and its sidebar row says
/// Interrupted until a follow-up ends normally. The agent still runs, so the store keeps `idle` (a follow-up still
/// reaches it); the follow-up goes to that agent.
#[gpui::test]
fn an_interrupted_reply_is_marked_and_the_row_says_interrupted(cx: &mut TestAppContext) {
    interrupted_turn(false, cx);
}

/// #35: the idle release (10 minutes) ends an interrupted thread's agent; the mark stays, now stored too, and a
/// follow-up resumes the session and clears it.
#[gpui::test]
fn the_idle_release_keeps_the_interrupted_mark(cx: &mut TestAppContext) {
    interrupted_turn(true, cx);
}

/// Interrupts a streaming reply, checks the mark, then (`release`) lets the idle release end the agent, then sends a
/// follow-up that ends normally.
fn interrupted_turn(release: bool, cx: &mut TestAppContext) {
    use super::thread::Interrupt;
    use super::thread_model::Item;
    use crate::ui::Status;
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    // As with hang: the fake's cut waits for a stdin line, so it runs as a second turn.
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    send(&thread, "cut", cx);
    super::threads_test::wait_until(cx, "the reply streaming", |cx| {
        thread.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Live { .. })))
    });
    thread.update_in(cx, |t, window, cx| t.interrupt(&Interrupt, window, cx));
    let ends = |n: usize, cx: &mut VisualTestContext| {
        super::threads_test::wait_until(cx, "the turn's end", |cx| {
            thread.read_with(cx, |t, _| {
                t.items.iter().filter(|i| matches!(i, Item::Done { .. })).count() == n
            })
        })
    };
    ends(2, cx);
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    thread.read_with(cx, |t, _| {
        let at = t
            .items
            .iter()
            .position(|i| matches!(i, Item::Text(s) if s == "walks the tree recursively. Play"))
            .expect("the cut-off text");
        assert_eq!(t.items.get(at + 1), Some(&Item::Interrupted), "{:?}", t.items);
    });
    let row_status = |cx: &mut VisualTestContext| {
        ws.read_with(cx, |ws, cx| ws.live_rows(cx).get(&id).map(|r| r.status))
    };
    assert_eq!(row_status(cx), Some(Status::Interrupted));
    let stored = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        f.store.lock().expect("lock").thread(id).expect("read").expect("row").status
    };
    super::threads_test::wait_until(cx, "the turn's end stored", |cx| stored(cx) == "idle");
    if release {
    // The idle release (10 minutes after the turn) ends the agent; the mark stays, live and stored. Waits for the
    // process to exit and the session's end to be written, so an `idle` written there can't land after the check.
    let pid = super::threads_test::resume::env_reports(&f.store, id)
        .last()
        .and_then(|e| e["pid"].as_i64())
        .expect("the fake reports its pid");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(10 * 60 + 5));
    crate::test_wait::wait_ticking(cx, "the idle agent released and exited", |cx| {
        !alive(pid) && thread.read_with(cx, |t, _| t.session.is_none())
    });
    // About 2 s for the pump to see the exit and write the session's end.
    for _ in 0..100 {
        cx.executor().advance_clock(std::time::Duration::from_millis(100));
        assert_eq!(stored(cx), "interrupted", "the release keeps the mark");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(row_status(cx), Some(Status::Interrupted));
    }

    send(&thread, "turn", cx);
    // The resumed fake may replay its first turn before this one: wait for the last turn to end cleanly.
    super::threads_test::wait_until(cx, "the follow-up's end", |cx| {
        thread.read_with(cx, |t, _| {
            !t.turn_running()
                && matches!(
                    t.items.iter().rev().find(|i| matches!(i, Item::Done { .. })),
                    Some(Item::Done { is_error: false, .. })
                )
        })
    });
    thread.read_with(cx, |t, _| assert_eq!(t.error, None, "the follow-up reached the agent"));
    assert_eq!(row_status(cx), Some(Status::Idle), "a follow-up clears the mark");
    super::threads_test::wait_until(cx, "idle stored", |cx| stored(cx) == "idle");
}

/// #34: an account whose own hooks add instructions (a SessionStart hook's context makes the model add a line) still
/// gets a generated title: the title call turns the account's hooks off, as T3 Code's does.
#[gpui::test]
fn an_account_with_hooks_still_gets_a_generated_title(cx: &mut TestAppContext) {
    use super::thread_extras::prefs::ThreadPrefs;
    setup(cx);
    let f = fixture(true);
    std::fs::create_dir_all(&f.account_dir).expect("account dir");
    std::fs::write(f.account_dir.join("fake-hook-context"), "").expect("hook marker");
    let (ws, cx) = open_workspace(&f, cx);
    cx.update(|_, cx| {
        cx.set_global(ThreadPrefs {
            path: None,
            settings: skyelab_core::ThreadSettings {
                generate_titles: true,
                ..Default::default()
            },
            diff: Default::default(),
            terminal: Default::default(),
            visual: Default::default(),
            dictation_locales: Vec::new(),
        })
    });
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    super::threads_test::wait_until(cx, "the generated title", |cx| {
        thread.read_with(cx, |t, _| t.title() == "Fake title from .claude-acme")
    });
    let log = std::fs::read_to_string(f.project_dir.join(".fake-title-call")).expect("title call");
    assert!(
        log.contains("arg=[--settings]\narg=[{\"disableAllHooks\":true}]\n"),
        "the call turns the account's hooks off: {log}"
    );
}
