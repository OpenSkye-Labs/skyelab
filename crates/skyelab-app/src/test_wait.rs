//! Waiting in gpui tests for work done by real processes (a fake agent, git), which can take many seconds on a
//! loaded machine.

use std::time::{Duration, Instant};

use gpui::{
    Action, App, AsyncApp, Context, Entity, Keystroke, Render, TestAppContext, VisualTestContext,
    Window,
};
use std::cell::RefCell;
use std::rc::Rc;

/// How long a wait may take before the test fails: by the clock, not by a count of polls, so a slow machine gets
/// the same budget and a stuck one still ends.
pub(crate) const DEADLINE: Duration = Duration::from_secs(60);

/// Polls `done` (after letting the app run) until it holds, failing the test after [`DEADLINE`].
pub(crate) fn wait_until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let until = Instant::now() + DEADLINE;
    while Instant::now() < until {
        run_until_idle(cx, until, what);
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for {what}");
}

/// `run_until_parked` with [`DEADLINE`]: for a test that runs a real folder watch, whose thread can keep waking work
/// (#267). `test_wait_watch_test` enforces it.
pub(crate) fn settle(cx: &TestAppContext, what: &str) {
    run_until_idle(cx, Instant::now() + DEADLINE, what);
}

// gpui's `add_window_view`, `dispatch_action`, `simulate_keystrokes` / `simulate_input` and `simulate_event` (every
// `simulate_mouse_*`, `simulate_click`) end in a bare `run_until_parked`. These do the same through the non-draining
// calls underneath (`add_window`, `Window::dispatch_action`, `Window::dispatch_keystroke`), then [`settle`].

/// `add_window_view`, settled under the deadline.
pub(crate) fn window_view<V: 'static + Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
) -> (Entity<V>, &mut VisualTestContext) {
    let window = cx.add_window(build);
    let view = window.root(cx).expect("a window just opened has its root");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    settle(cx, "the window opened");
    (view, cx)
}

/// `dispatch_action`, settled under the deadline.
pub(crate) fn act(cx: &mut VisualTestContext, action: impl Action) {
    cx.update(|window, cx| window.dispatch_action(action.boxed_clone(), cx));
    settle(cx, action.name());
}

/// `simulate_keystrokes` (space-separated, as gpui parses them), settled under the deadline.
pub(crate) fn keys(cx: &mut VisualTestContext, keys: &str) {
    let os = cx.update(|_, cx| cx.platform_info().os);
    for key in keys.split(' ') {
        let key = Keystroke::parse_with_os(key, os).expect("a valid keystroke");
        cx.update(|window, cx| window.dispatch_keystroke(key, cx));
    }
    settle(cx, keys);
}

/// `run_until_parked`, one task at a time against `until`: an app that never goes idle (work woken from another
/// thread, such as a folder watch, faster than it runs) fails the test with a message, where `run_until_parked`
/// spun past nextest's 180 s kill with none (#242).
fn run_until_idle(cx: &TestAppContext, until: Instant, what: &str) {
    let executor = cx.executor();
    while executor.tick() {
        if Instant::now() >= until {
            let queued = executor
                .dispatcher()
                .as_test()
                .map(|d| d.scheduler().pending_task_counts());
            panic!(
                "timed out waiting for {what}: the app never went idle ((foreground, background) tasks queued: {queued:?})"
            );
        }
    }
}

/// [`wait_until`] for work that also waits on the executor's clock (a retry timer, an exit watch): each poll moves
/// that clock 100 ms on, so the timers fire while the real process takes its time. Unix only: its callers drive the
/// fake agent, a shell script.
#[cfg(unix)]
pub(crate) fn wait_ticking(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    wait_until(cx, what, |cx| {
        // Only the clock: `advance_clock` also runs the executor with no deadline; `wait_until` runs it next.
        if let Some(d) = cx.executor().dispatcher().as_test() {
            d.scheduler().clock().advance(Duration::from_millis(100));
        }
        done(cx)
    });
}

/// Shuts `cx`'s app down when the test's thread ends. gpui's test teardown quits through the test platform, which does
/// nothing, so no window or view was ever dropped: every agent and shell a test started ran until the test binary
/// exited (about 200 fake agents by the end of the app suite). This runs `App::shutdown`, as the real app's quit does:
/// quit hooks run and the windows drop with every view in them, which ends their processes.
pub(crate) fn shut_down_at_test_end(cx: &mut App) {
    /// Each app, and a token whose other copy its quit hook holds: a shut down or released app has dropped that hook.
    struct Apps(RefCell<Vec<(AsyncApp, Rc<()>)>>);
    impl Drop for Apps {
        fn drop(&mut self) {
            for (app, token) in self.0.take() {
                if Rc::strong_count(&token) > 1 {
                    // A panic here (in a thread-local destructor) would abort the whole test binary.
                    let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        app.update(|cx| cx.shutdown())
                    }));
                    if ended.is_err() {
                        eprintln!(
                            "shutting the test's app down failed: what it started may still run"
                        );
                    }
                }
            }
        }
    }
    thread_local!(static APPS: Apps = const { Apps(RefCell::new(Vec::new())) });
    let token = Rc::new(());
    let held = token.clone();
    cx.on_app_quit(move |_| {
        let _ = &held;
        async {}
    })
    .detach();
    APPS.with(|apps| apps.0.borrow_mut().push((cx.to_async(), token)));
}

#[cfg(test)]
mod tests {
    use super::run_until_idle;
    use gpui::{Render, TestAppContext};
    use std::task::Poll;
    use std::time::{Duration, Instant};

    struct Blank;
    impl Render for Blank {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            gpui::Empty
        }
    }

    /// The waits stay bounded: `run_until_parked` and `advance_clock` run the executor with no deadline, and a
    /// never-idle app then hung a test past nextest's kill with no message (#242).
    #[test]
    fn the_waits_never_run_the_executor_unbounded() {
        let src = include_str!("test_wait.rs");
        let body = src
            .split("#[cfg(test)]\nmod tests")
            .next()
            .expect("helpers");
        for call in [".run_until_parked()", ".advance_clock("] {
            assert!(
                !body.contains(call),
                "test_wait calls {call}: use run_until_idle"
            );
        }
    }

    /// A task that wakes itself forever keeps the executor busy: the wait ends at its deadline with a message, where
    /// `run_until_parked` never returned (#242).
    #[gpui::test]
    #[should_panic(expected = "never went idle")]
    fn an_app_that_never_goes_idle_fails_the_wait_instead_of_hanging(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Blank);
        cx.executor()
            .spawn(std::future::poll_fn(|w| {
                w.waker().wake_by_ref();
                Poll::<()>::Pending
            }))
            .detach();
        run_until_idle(
            cx,
            Instant::now() + Duration::from_millis(200),
            "a busy app",
        );
    }
}

/// The fake https remote (`skyelab-git`'s test server), loaded once for every test that pushes or clones over https.
#[cfg(all(unix, debug_assertions))]
#[path = "../../skyelab-git/tests/support/https_remote.rs"]
pub(crate) mod https_remote;
