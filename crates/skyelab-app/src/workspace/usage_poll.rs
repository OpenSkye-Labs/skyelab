//! Asks each account's own CLI for its usage limits while Usage or the details card is shown
//! (`skyelab_agent::usage_limits`; docs/decisions/agents.md, "Usage limits are asked of the account's CLI"). The
//! readings go into the store like a turn's, so the page and the card read them the way they always have; what agents
//! report during turns stays the other source. Nothing is asked while neither is shown.

use super::Workspace;
use super::login_status::Bins;
use gpui::{App, AppContext as _, Context, Entity, Global, Subscription, Task};
use skyelab_agent::Limits;
use skyelab_core::{Account, Provider};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How often a shown account is asked, like T3's provider refresh.
const EVERY: Duration = Duration::from_secs(5 * 60);
/// The longest wait: after repeated failures, and for an account with no limits to read (signed out, an API key).
const MAX: Duration = Duration::from_secs(60 * 60);
/// How often the poller looks at what is shown and which account is due.
const TICK: Duration = Duration::from_secs(30);

#[derive(Default)]
struct AccountPoll {
    next: Option<Instant>,
    failures: u32,
    in_flight: bool,
    error: Option<String>,
}

/// When each account is next asked, shared by every window and by the machine-resources publisher
/// (`machine_resources.rs`), so an account is never asked more often however many of them want its limits.
#[derive(Default)]
struct Schedule(HashMap<String, AccountPoll>);
impl Global for Schedule {}

/// Notified after every answer, whoever asked, so each window showing usage reads the store again.
pub(crate) struct Answers;

struct SharedAnswers(Entity<Answers>);
impl Global for SharedAnswers {}

fn answers(cx: &mut App) -> Entity<Answers> {
    if let Some(a) = cx.try_global::<SharedAnswers>() {
        return a.0.clone();
    }
    let entity = cx.new(|_| Answers);
    cx.set_global(SharedAnswers(entity.clone()));
    entity
}

/// A window's own ticker; the schedule it follows is the app's [`Schedule`].
#[derive(Default)]
pub(super) struct UsagePoll {
    ticking: bool,
    _tick: Option<Task<()>>,
    _answers: Option<Subscription>,
}

/// The last poll's failure per account id, for the Usage page.
pub(crate) fn errors(cx: &App) -> HashMap<String, String> {
    cx.try_global::<Schedule>().map_or_else(HashMap::new, |s| {
        s.0.iter()
            .filter_map(|(id, p)| Some((id.clone(), p.error.clone()?)))
            .collect()
    })
}

/// Makes every account due now, as if none had been asked.
#[cfg(all(test, unix))] // its one caller drives a fake agent script
pub(crate) fn forget_schedule(cx: &mut App) {
    cx.set_global(Schedule::default());
}

/// Asks each of `accounts` that is due for its limits and stores the readings; every answer notifies [`Answers`].
pub(crate) fn ask_due(accounts: &[Account], bins: &Bins, store: &super::SharedStore, cx: &mut App) {
    let now = Instant::now();
    for account in accounts.iter().cloned() {
        let poll = cx
            .default_global::<Schedule>()
            .0
            .entry(account.id.clone())
            .or_default();
        if poll.in_flight || poll.next.is_some_and(|n| n > now) {
            continue;
        }
        poll.in_flight = true;
        let bin = match account.provider {
            Provider::Claude => bins.claude.clone(),
            Provider::Codex => bins.codex.clone(),
            Provider::Cursor => bins.cursor.clone(),
            Provider::Antigravity => bins.antigravity.clone(),
        };
        let (store, id) = (store.clone(), account.id.clone());
        let read = cx.background_spawn(async move {
            let Limits::Readings(events) = skyelab_agent::usage_limits(&bin, &account)? else {
                return anyhow::Ok(false);
            };
            let payloads = events
                .iter()
                .map(serde_json::to_string)
                .collect::<Result<Vec<_>, _>>()?;
            super::lock(&store)?.record_usage(&account.id, &payloads, crate::ui::now_ms())?;
            Ok(true)
        });
        cx.spawn(async move |cx| {
            let got = read.await;
            cx.update(|cx| {
                answered(&id, got, cx);
                answers(cx).update(cx, |_, cx| cx.notify());
            });
        })
        .detach();
    }
}

fn answered(id: &str, got: anyhow::Result<bool>, cx: &mut App) {
    let Some(poll) = cx.default_global::<Schedule>().0.get_mut(id) else {
        return;
    };
    poll.in_flight = false;
    let wait = match got {
        Ok(read) => {
            (poll.failures, poll.error) = (0, None);
            if read { EVERY } else { MAX }
        }
        Err(e) => {
            poll.failures += 1;
            poll.error = Some(format!("{e:#}"));
            backoff(poll.failures)
        }
    };
    poll.next = Some(Instant::now() + wait);
}

/// The wait after `failures` failures in a row: doubling from [`EVERY`], never past [`MAX`].
fn backoff(failures: u32) -> Duration {
    EVERY.saturating_mul(1 << failures.min(8)).min(MAX)
}

impl Workspace {
    pub(super) fn usage_shown(&self, _cx: &gpui::App) -> bool {
        // A remote's accounts live on its machine; only this machine's CLIs are asked.
        !self.is_remote()
            // The card isn't drawn on a page with no thread (#262).
            && ((self.details_open && !self.page.is_full())
                || self.utility() == Some(super::settings_tab::Utility::Usage))
    }

    /// Starts polling if usage is shown and nothing polls yet; it stops by itself once neither is shown.
    pub(super) fn poll_usage(&mut self, cx: &mut Context<Self>) {
        if self.usage_poll.ticking || !self.usage_shown(cx) {
            return;
        }
        self.usage_poll.ticking = true;
        if self.usage_poll._answers.is_none() {
            let answers = answers(cx);
            self.usage_poll._answers = Some(cx.observe(&answers, |ws, _, cx| {
                if ws.usage_shown(cx) {
                    ws.refresh_usage(cx);
                    ws.reload_usage(cx);
                }
            }));
        }
        self.usage_poll._tick = Some(cx.spawn(async move |this, cx| {
            while this
                .update(cx, |ws, cx| ws.poll_usage_tick(cx))
                .unwrap_or(false)
            {
                cx.background_executor().timer(TICK).await;
            }
        }));
    }

    /// Asks every due account once; `false` (and polling stops) when usage isn't shown any more.
    fn poll_usage_tick(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.usage_shown(cx) {
            self.usage_poll.ticking = false;
            return false;
        }
        let (accounts, bins) = (self.config.accounts.clone(), self.login_bins(cx));
        let store = self.backend.store.clone();
        ask_due(&accounts, &bins, &store, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{EVERY, MAX, backoff};

    #[test]
    fn failures_back_off_to_an_hour() {
        assert_eq!(backoff(1), EVERY * 2);
        assert_eq!(backoff(2), EVERY * 4);
        assert_eq!(backoff(4), MAX);
        assert_eq!(backoff(40), MAX, "no overflow");
    }
}
