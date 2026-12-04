//! Usage (T3's Usage page): every account side by side, from what this machine stored. Each account's
//! newest limit readings, and what its turns cost and used today, in 7 and in 30 days, per account and per project,
//! with a daily chart. Spend is the agents' own reports (Result events); limits are their RateLimit events plus what
//! the usage poll (`usage_poll.rs`) asks each account's CLI while this page or the details card is shown.

use super::details_panel::{AccountUsage, account_usage};
use gpui::{App, AppContext as _, Context, FocusHandle, Focusable, Task};
use skyelab_core::AccountsConfig;
use skyelab_store::usage::{self, Range, Spend, UsageDay};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// What the page shows its bars and chart in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Metric {
    #[default]
    Cost,
    Tokens,
}

impl Metric {
    pub(super) fn of(self, s: &Spend) -> f64 {
        match self {
            Metric::Cost => s.cost_usd,
            Metric::Tokens => s.tokens() as f64,
        }
    }
}

/// One read of the store: limits per account, and the window's turns grouped per account, project and day.
#[derive(Debug, Clone, Default)]
pub struct UsageData {
    pub accounts: Vec<AccountUsage>,
    pub rows: Vec<UsageDay>,
    pub projects: HashMap<i64, String>,
}

/// One account's line on the page, for the chosen range.
#[derive(Debug, Clone, PartialEq)]
pub struct AccountLine {
    pub usage: AccountUsage,
    pub spend: Spend,
    /// Its part of every account's total in the chosen metric, 0 to 1.
    pub share: f64,
}

/// One project's spend under one account, for the chosen range.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectLine {
    pub project: String,
    pub account_id: String,
    pub spend: Spend,
}

/// What render draws: derived from [`UsageData`] when it loads or the range or metric changes, never per frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UsageView {
    pub accounts: Vec<AccountLine>,
    /// Per day of the chart (today last): each account's value in the chosen metric, in `accounts` order. As many
    /// days as the chosen range ([`chart_days`]).
    pub days: Vec<Vec<f64>>,
    /// The tallest day's total, for the chart's scale.
    pub peak: f64,
    pub projects: Vec<ProjectLine>,
    pub total: Spend,
    /// Connected machines whose spend `total` and `days` include (each day's last value, after this machine's
    /// accounts); 0 when only this machine's.
    pub machines: usize,
}

impl UsageView {
    /// Adds what each connected machine's accounts spent there (`spend`, one list per machine), in the range and the
    /// chart's days, so the total and the chart cover every machine as T3's usage does.
    pub fn add_machines(
        &mut self,
        spend: &[Vec<skyelab_protocol::DaySpend>],
        range: Range,
        metric: Metric,
    ) {
        let of = |d: &skyelab_protocol::DaySpend| match metric {
            Metric::Cost => d.cost_micros as f64 / 1e6,
            Metric::Tokens => d.tokens as f64,
        };
        let days = self.days.len();
        for (i, values) in self.days.iter_mut().enumerate() {
            let ago = (days - 1 - i) as u16;
            values.push(
                spend
                    .iter()
                    .flatten()
                    .filter(|d| d.days_ago == ago)
                    .map(of)
                    .sum(),
            );
        }
        for d in spend
            .iter()
            .flatten()
            .filter(|d| i64::from(d.days_ago) < range.days())
        {
            self.total.cost_usd += d.cost_micros as f64 / 1e6;
            self.total.unsplit = self.total.unsplit.saturating_add(d.tokens);
            self.total.turns = self.total.turns.saturating_add(u64::from(d.turns));
        }
        self.peak = (self.days.iter())
            .map(|d| d.iter().sum::<f64>())
            .fold(0.0, f64::max);
        // Only machines the total includes: spend inside the range.
        self.machines = (spend.iter())
            .filter(|s| s.iter().any(|d| i64::from(d.days_ago) < range.days()))
            .count();
    }
}

/// How many daily bars the chart draws for `range`: the range's own days, and a week for Today (the store keeps days,
/// not hours, and one bar shows no trend).
pub fn chart_days(range: Range) -> i64 {
    range.days().max(7)
}

/// Builds the page's lines: accounts in accounts.toml order (each one, even with no turns), projects by the chosen
/// metric, highest first.
pub fn derive(data: &UsageData, range: Range, metric: Metric) -> UsageView {
    let total = usage::spend(&data.rows, range, |_| true);
    let accounts: Vec<AccountLine> = data
        .accounts
        .iter()
        .map(|a| {
            let spend = usage::spend(&data.rows, range, |r| r.account_id == a.id);
            let all = metric.of(&total);
            AccountLine {
                usage: a.clone(),
                share: if all > 0.0 {
                    metric.of(&spend) / all
                } else {
                    0.0
                },
                spend,
            }
        })
        .collect();
    let per_account: Vec<Vec<Spend>> = accounts
        .iter()
        .map(|a| usage::daily(&data.rows, |r| r.account_id == a.usage.id))
        .collect();
    let days: Vec<Vec<f64>> = (usage::DAYS - chart_days(range)..usage::DAYS)
        .map(|d| {
            per_account
                .iter()
                .map(|a| metric.of(&a[d as usize]))
                .collect()
        })
        .collect();
    let peak = days
        .iter()
        .map(|d| d.iter().sum::<f64>())
        .fold(0.0, f64::max);
    let mut keys: Vec<(i64, &str)> = data
        .rows
        .iter()
        .map(|r| (r.project_id, r.account_id.as_str()))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    let mut projects: Vec<ProjectLine> = keys
        .into_iter()
        .map(|(p, a)| ProjectLine {
            project: data
                .projects
                .get(&p)
                .cloned()
                .unwrap_or_else(|| "Removed project".into()),
            account_id: a.to_owned(),
            spend: usage::spend(&data.rows, range, |r| {
                r.project_id == p && r.account_id == a
            }),
        })
        .filter(|l| l.spend.turns > 0)
        .collect();
    projects.sort_by(|a, b| metric.of(&b.spend).total_cmp(&metric.of(&a.spend)));
    UsageView {
        accounts,
        days,
        peak,
        projects,
        total,
        machines: 0,
    }
}

/// Local midnight today, in ms since the epoch.
pub(crate) fn today_start() -> i64 {
    use chrono::{Local, TimeZone as _};
    let midnight = Local::now().date_naive().and_hms_opt(0, 0, 0);
    // A DST gap at midnight has no local midnight: UTC's is a day boundary too.
    midnight.map_or_else(super::super::ui::now_ms, |m| {
        Local
            .from_local_datetime(&m)
            .earliest()
            .map_or_else(|| m.and_utc().timestamp_millis(), |t| t.timestamp_millis())
    })
}

pub struct UsagePage {
    focus: FocusHandle,
    pub range: Range,
    pub metric: Metric,
    /// `None` until the first read lands.
    pub data: Option<UsageData>,
    /// The accounts the first read is reading, named beside its spinner.
    pub reading: Vec<gpui::SharedString>,
    /// A read is under way.
    pub loading: bool,
    pub view: UsageView,
    pub(super) account: Option<String>,
    pub(super) hovered_day: Option<usize>,
    pub(super) configured: Vec<skyelab_core::Account>,
    pub(super) scroll: gpui::ScrollHandle,
    _login_changes: gpui::Subscription,
    /// Other machines' accounts come and go as they connect and report.
    _machines: gpui::Subscription,
    /// The read in flight; a newer one replaces it.
    _load: Option<Task<()>>,
}

impl UsagePage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let login = super::login_status::LoginStatus::shared(cx);
        let changes = cx.observe(&login, |_, _, cx| cx.notify());
        let machines = crate::environment::Machines::shared(cx);
        let machines = cx.observe(&machines, |this, _, cx| this.rederive(cx));
        Self {
            focus: cx.focus_handle(),
            range: Range::default(),
            metric: Metric::default(),
            data: None,
            reading: Vec::new(),
            loading: false,
            view: UsageView::default(),
            account: None,
            hovered_day: None,
            configured: Vec::new(),
            scroll: Default::default(),
            _login_changes: changes,
            _machines: machines,
            _load: None,
        }
    }

    /// Reads every account's limits and the last 30 days of turns off the UI thread.
    pub fn reload(
        &mut self,
        store: Arc<Mutex<skyelab_store::Store>>,
        config: &AccountsConfig,
        errors: HashMap<String, String>,
        cx: &mut Context<Self>,
    ) {
        self.configured.clone_from(&config.accounts);
        let accounts = self.configured.clone();
        self.reading = accounts.iter().map(|a| a.label.clone().into()).collect();
        self.loading = true;
        let since = usage::since(today_start());
        let executor = cx.background_executor().clone();
        let read = cx.background_spawn(async move {
            if cfg!(debug_assertions) && std::env::var_os("SKYELAB_VERIFY_USAGE_LOADING").is_some()
            {
                executor.timer(std::time::Duration::from_secs(6)).await;
            }
            let s = super::lock(&store)?;
            let projects = s
                .list_projects()?
                .into_iter()
                .map(|p| (p.id, p.name))
                .collect();
            anyhow::Ok(UsageData {
                accounts: accounts
                    .iter()
                    .map(|a| account_usage(&s, a, &errors))
                    .collect(),
                rows: s.usage_days(since)?,
                projects,
            })
        });
        self._load = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match read {
                    Ok(data) => {
                        this.data = Some(data);
                        this.rederive(cx);
                    }
                    // Not spinning on: the next open or poll reads again.
                    Err(e) => {
                        eprintln!("reading usage failed: {e:#}");
                        this.reading.clear();
                        cx.notify();
                    }
                }
            });
        }));
    }

    pub(super) fn set_range(&mut self, range: Range, cx: &mut Context<Self>) {
        self.range = range;
        self.rederive(cx);
    }

    pub(super) fn set_metric(&mut self, metric: Metric, cx: &mut Context<Self>) {
        self.metric = metric;
        self.rederive(cx);
    }

    pub(super) fn set_account(&mut self, account: Option<String>, cx: &mut Context<Self>) {
        self.account = account;
        self.rederive(cx);
    }

    fn rederive(&mut self, cx: &mut Context<Self>) {
        if let Some(data) = &self.data {
            if let Some(id) = &self.account
                && data.accounts.iter().any(|account| &account.id == id)
            {
                let mut filtered = data.clone();
                filtered.accounts.retain(|account| &account.id == id);
                filtered.rows.retain(|row| &row.account_id == id);
                self.view = derive(&filtered, self.range, self.metric);
            } else {
                self.account = None;
                self.view = derive(data, self.range, self.metric);
                // Every account of every machine: connected machines' spend too, as their resources publish it.
                let machines = crate::environment::Machines::shared(cx);
                let spend: Vec<Vec<_>> = (machines.read(cx).all())
                    .map(|(_, r)| r.accounts.iter().flat_map(|a| a.spend.clone()).collect())
                    .collect();
                self.view.add_machines(&spend, self.range, self.metric);
            }
        }
        cx.notify();
    }
}

impl Focusable for UsagePage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

#[cfg(all(test, unix))] // the fake agents are shell scripts
#[path = "usage_page_test.rs"]
mod usage_page_test;
