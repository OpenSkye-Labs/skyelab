//! Opt-in product analytics: the consent gate, where events go, the PostHog sender and the crash hook. The events
//! and their allowlist are `skyelab_core::analytics`; docs/decisions/platform.md ("Analytics") says why.
//!
//! Nothing leaves before the user says yes. A debug build never sends: it logs each event to the debug log and, with
//! `SKYELAB_ANALYTICS_LOG=<path>`, appends it as a JSON line there. A release build sends only when it was built with
//! `POSTHOG_PROJECT_TOKEN` (compiled in; never read at run time).

use skyelab_core::analytics::{self as core, Event, Stamped};
use skyelab_core::debug::{self, Entry, Kind};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

mod consent;
pub(crate) mod queue;
pub(crate) use consent::{WHAT_IS_SENT, ask_if_needed, consent_on, install, set_consent};
use queue::Queue;

/// PostHog US Cloud's batch endpoint.
pub(crate) const BATCH_URL: &str = "https://us.i.posthog.com/batch/";
const TOKEN: Option<&str> = option_env!("POSTHOG_PROJECT_TOKEN");
const SEND_EVERY: Duration = Duration::from_secs(30);
const SEND_LIMIT: Duration = Duration::from_secs(10);
/// How long quitting waits for the last batch.
pub(crate) const QUIT_LIMIT: Duration = Duration::from_secs(2);
/// Made on the first finished turn, so `first_in_install` is true once.
const FIRST_TURN: &str = "analytics-first-turn";

/// Where events go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sink {
    /// The debug log, plus the `SKYELAB_ANALYTICS_LOG` file when set.
    Log,
    /// PostHog, with this project token.
    Network(&'static str),
}

/// A debug build logs, whatever the token; a release build sends only with a token.
pub(crate) fn sink_for(debug_build: bool, token: Option<&'static str>) -> Option<Sink> {
    if debug_build {
        Some(Sink::Log)
    } else {
        token.filter(|t| !t.trim().is_empty()).map(Sink::Network)
    }
}

/// This build's sink.
pub(crate) fn build_sink() -> Option<Sink> {
    sink_for(cfg!(debug_assertions), TOKEN)
}

struct State {
    on: bool,
    sink: Option<Sink>,
    id: Option<String>,
    dir: Option<PathBuf>,
    log: Option<PathBuf>,
    queue: Queue,
    launched: bool,
    /// A turn finished this run, so the first-turn mark is settled (checked on disk once).
    turned: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    on: false,
    sink: None,
    id: None,
    dir: None,
    log: None,
    queue: Queue::new(),
    launched: false,
    turned: false,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Records `event` when the user opted in and this build has a sink; otherwise does nothing.
pub(crate) fn track(event: Event) {
    let mut s = state();
    if !s.on {
        return;
    }
    let Some(sink) = s.sink else {
        return;
    };
    let event = match event {
        Event::TurnCompleted(mut t) => {
            t.first_in_install =
                !std::mem::replace(&mut s.turned, true) && s.dir.as_deref().is_some_and(first_turn);
            Event::TurnCompleted(t)
        }
        e => e,
    };
    let stamped = Stamped::now(event);
    match sink {
        Sink::Network(_) => s.queue.push(stamped),
        Sink::Log => {
            let line = core::event_json(s.id.as_deref().unwrap_or_default(), &stamped).to_string();
            debug::record(|| {
                Entry::new(Kind::Analytics, stamped.event.name()).detail(line.clone())
            });
            if let Some(path) = &s.log
                && let Err(e) = append(path, &line)
            {
                eprintln!("analytics log {}: {e}", path.display());
            }
        }
    }
}

/// Tracks the user opening `page`.
pub(crate) fn open_page(page: skyelab_core::analytics::Page) {
    track(Event::PageOpened(page));
}

/// Tracks a git or GitHub action's result; a run of several (Commit & push) that failed counts against the first.
pub(crate) fn track_git(actions: &[core::GitAction], error: Option<&anyhow::Error>) {
    let failure = error.map(|e| core::git_failure(&format!("{e:#}")));
    let counted = if failure.is_some() {
        &actions[..actions.len().min(1)]
    } else {
        actions
    };
    for action in counted {
        track(Event::Git {
            action: *action,
            failure,
        });
    }
}

/// Runs a one-shot generation and tracks its kind, whether it worked and how long it took (never its text).
pub(crate) fn timed<T, E>(
    kind: core::Generation,
    run: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let start = std::time::Instant::now();
    let result = run();
    track(Event::Generated {
        kind,
        ok: result.is_ok(),
        duration_ms: u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
    });
    result
}

/// The accounts added and folders bound by a saved edit of accounts.toml.
pub(crate) fn track_accounts(
    before: &skyelab_core::AccountsConfig,
    after: &skyelab_core::AccountsConfig,
) {
    core::account_changes(before, after)
        .into_iter()
        .for_each(track);
}

fn append(path: &Path, line: &str) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(f, "{line}")
}

/// Whether this is the install's first finished turn (marks it, so only once).
fn first_turn(dir: &Path) -> bool {
    let path = dir.join(FIRST_TURN);
    !path.exists()
        && std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(&path, ""))
            .is_ok()
}

/// How a run starts analytics: the saved answer, this build's sink and where files go.
pub(crate) struct Start {
    pub consent: Option<bool>,
    pub sink: Option<Sink>,
    /// The app's data dir: the install id, the crash spool, the first-turn mark.
    pub dir: Option<PathBuf>,
    /// `SKYELAB_ANALYTICS_LOG`, debug builds only.
    pub log: Option<PathBuf>,
}

/// Sets up this run: with consent on, the id, last run's crash and `app_launched`; with it off, last run's crash is
/// deleted unsent. Then the panic hook (once per process).
pub(crate) fn start(start: Start) {
    {
        let mut s = state();
        s.sink = start.sink;
        s.dir = start.dir;
        s.log = start.log;
        s.on = false;
        s.id = None;
        s.launched = false;
        s.turned = false;
        s.queue = Queue::new();
    }
    let dir = state().dir.clone();
    let crash = dir.as_deref().and_then(core::take_spool);
    if start.consent == Some(true) {
        turn_on();
        if let Some(crash) = crash {
            track(crash);
        }
    }
    install_panic_hook();
}

/// Turns sending on for this run (making the install id if needed) and reports the launch once.
fn turn_on() {
    let first_launch = {
        let mut s = state();
        if s.sink.is_none() {
            return;
        }
        s.on = true;
        let made = match (&s.id, &s.dir) {
            (None, Some(dir)) => core::install_id(dir).ok(),
            _ => None,
        };
        let first = made.as_ref().is_some_and(|(_, first)| *first);
        if let Some((id, _)) = made {
            s.id = Some(id);
        }
        if s.launched {
            return;
        }
        s.launched = true;
        first
    };
    track(Event::AppLaunched { first_launch });
}

/// Turns sending off now; queued events are dropped.
pub(crate) fn turn_off() {
    let mut s = state();
    s.on = false;
    s.queue = Queue::new();
}

/// Sends what is queued as one batch to PostHog, within `limit`. A failed POST drops the batch.
pub(crate) fn flush(limit: Duration) {
    flush_with(limit, skyelab_client::release::post_json);
}

/// [`flush`] through `send(url, body, limit)`.
pub(crate) fn flush_with(
    limit: Duration,
    send: impl FnOnce(&str, &[u8], Duration) -> std::io::Result<()>,
) {
    let (token, id, events) = {
        let mut s = state();
        let Some(Sink::Network(token)) = s.sink else {
            return;
        };
        (token, s.id.clone().unwrap_or_default(), s.queue.take())
    };
    if events.is_empty() {
        return;
    }
    let body = core::batch_body(token, &id, &events);
    if let Err(e) = send(BATCH_URL, &body, limit) {
        debug::record(|| Entry::new(Kind::Analytics, "batch").failed(&e.to_string()));
    }
}

#[cfg(test)]
pub(crate) fn queued() -> usize {
    state().queue.len()
}

/// The sender thread of a build with a network sink: one batch every 30 s.
pub(crate) fn start_sender() {
    if !matches!(state().sink, Some(Sink::Network(_))) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("analytics".into())
        .spawn(|| {
            loop {
                std::thread::sleep(SEND_EVERY);
                flush(SEND_LIMIT);
            }
        });
    if let Err(e) = spawned {
        eprintln!("analytics sender: {e}");
    }
}

/// Spools a crash for the next launch (only while consent is on and a sink exists), then runs the hook that was
/// there before.
fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            spool_crash(info);
            previous(info);
        }));
    });
}

fn spool_crash(info: &std::panic::PanicHookInfo<'_>) {
    // try_lock: a panic while the state is held must not deadlock its own hook.
    let dir = match STATE.try_lock() {
        Ok(s) if s.on && s.sink.is_some() => s.dir.clone(),
        _ => None,
    };
    if let (Some(dir), Some(at)) = (dir, info.location()) {
        let crash = core::crash_event(at.file(), at.line(), std::thread::current().name());
        let _ = core::write_spool(&dir, &crash);
    }
}
