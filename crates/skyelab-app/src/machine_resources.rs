//! This machine's resources (protocol 1.9) for the machines it shares with: the agent CLIs installed here, their
//! models and modes, the accounts in accounts.toml with their sign-in and usage limits. Never a path, an email or a
//! token: an account's sign-in goes out as yes or no.

use crate::workspace::details_panel::AccountUsage;
use crate::workspace::login_status::{Bins, LoginStatus, Status};
use gpui::{App, AppContext as _};
use skyelab_agent::ModelInfo;
use skyelab_core::published_id::{is_private, publish};
use skyelab_core::{Account, Provider};
use skyelab_protocol::{AccountInfo, MachineResources, ModelOption, ProviderInfo, UsageLimit};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How often the set is rebuilt while another machine watches it (usage and sign-in change on their own).
const EVERY: Duration = Duration::from_secs(15);

/// What [`build`] reads. Versions are per [`Provider::ALL`], `None` for a CLI that isn't installed.
pub(crate) struct Inputs<'a> {
    pub accounts: &'a [Account],
    pub signed_in: &'a dyn Fn(&Account) -> Option<bool>,
    pub usage: &'a [AccountUsage],
    /// The Usage page's rows for the last 30 days (`Store::usage_days`), summed per account and day for the spend.
    pub spend: &'a [skyelab_store::usage::UsageDay],
    pub versions: &'a [Option<String>],
    pub codex_models: &'a [ModelInfo],
    /// Cursor's and Antigravity's, as last listed here (`machine_models`).
    pub listed: &'a crate::machine_models::KnownListed,
    pub now_ms: i64,
    /// Keys the opaque id an email-shaped account id goes out as (`skyelab_core::published_id`).
    /// `None` (no secret could be made): accounts with an email-shaped id are left out.
    pub secret: Option<&'a str>,
}

pub(crate) fn kind(p: Provider) -> String {
    p.label().to_lowercase()
}

pub(crate) fn option(m: &ModelInfo) -> ModelOption {
    ModelOption {
        id: m.id.clone(),
        label: m.label.clone(),
        efforts: m.efforts.clone(),
        default_effort: m.default_effort.clone(),
        is_default: m.is_default,
    }
}

/// A model another machine offers, as this machine's picker lists it.
pub(crate) fn info(m: &ModelOption) -> ModelInfo {
    ModelInfo {
        id: m.id.clone(),
        label: m.label.clone(),
        efforts: m.efforts.clone(),
        default_effort: m.default_effort.clone(),
        is_default: m.is_default,
    }
}

pub(crate) fn build(i: &Inputs) -> MachineResources {
    let modes: Vec<String> = skyelab_agent::Mode::ALL
        .iter()
        .map(|m| m.as_str().to_owned())
        .collect();
    let providers = Provider::ALL
        .iter()
        .enumerate()
        .map(|(n, &p)| ProviderInfo {
            kind: kind(p),
            label: p.label().to_owned(),
            version: i.versions.get(n).cloned().flatten(),
            models: match p {
                Provider::Claude => skyelab_agent::CLAUDE_MODELS
                    .iter()
                    .map(|(id, label)| ModelOption {
                        id: (*id).to_owned(),
                        label: (*label).to_owned(),
                        efforts: skyelab_agent::CLAUDE_EFFORTS
                            .iter()
                            .map(|e| (*e).to_owned())
                            .collect(),
                        ..ModelOption::default()
                    })
                    .collect(),
                Provider::Codex => i.codex_models.iter().map(option).collect(),
                Provider::Cursor | Provider::Antigravity => {
                    let ids: Vec<&str> = (i.accounts.iter())
                        .filter(|a| a.provider == p)
                        .map(|a| a.id.as_str())
                        .collect();
                    i.listed.common(p, &ids).iter().map(option).collect()
                }
            },
            permission_modes: modes.clone(),
        })
        .collect();
    let accounts = i
        .accounts
        .iter()
        .filter_map(|a| {
            let id = publish(&a.id, i.secret)?;
            let usage = i.usage.iter().find(|u| u.id == a.id);
            // Only a refusal the details card would still show: an old one with no reset time ages out.
            let limited = usage
                .filter(|u| {
                    crate::workspace::details_panel::limit_text(u.limited, u.limited_ms, i.now_ms)
                        .is_some()
                })
                .and_then(|u| u.limited);
            Some(AccountInfo {
                // Nothing that looks like an email leaves: the id goes out keyed, the label as the id or a neutral name.
                id,
                label: match (a.label.contains('@'), is_private(&a.id)) {
                    (false, _) => a.label.clone(),
                    (true, false) => a.id.clone(),
                    (true, true) => format!("{} account", a.provider.label()),
                },
                provider: kind(a.provider),
                signed_in: (i.signed_in)(a),
                usage: usage
                    .map(|u| {
                        u.windows
                            .iter()
                            .map(|w| UsageLimit {
                                label: w.label.to_owned(),
                                used_percent: (w.used.max(0.) * 100.).round().min(1000.) as u16,
                                resets_at: w.resets_at,
                                at_ms: w.at_ms,
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                limited: limited.is_some(),
                limited_until: limited.flatten(),
                spend: spend_of(i.spend, &a.id),
                // Per account for the providers whose CLI lists per account: a thread offers its own account's.
                models: (i.listed.for_account(&a.id).of(a.provider).iter())
                    .map(option)
                    .collect(),
            })
        })
        .collect();
    MachineResources {
        providers,
        accounts,
    }
}

/// Account `id`'s turns per day, today first; days with none are left out.
fn spend_of(rows: &[skyelab_store::usage::UsageDay], id: &str) -> Vec<skyelab_protocol::DaySpend> {
    let daily = skyelab_store::usage::daily(rows, |r| r.account_id == id);
    (daily.iter().rev().enumerate())
        .filter(|(_, s)| s.turns > 0)
        .map(|(ago, s)| skyelab_protocol::DaySpend {
            days_ago: ago as u16,
            cost_micros: (s.cost_usd.max(0.) * 1e6).round() as u64,
            tokens: s.tokens(),
            turns: u32::try_from(s.turns).unwrap_or(u32::MAX),
        })
        .collect()
}

/// Account `account`'s own models there, where that machine keeps one list per account (Cursor, Antigravity).
/// The models a remote thread on `account` offers: its own account's list, else its provider's. Where that machine
/// lists per account (Cursor, Antigravity; `per_account`: it speaks 1.14), a sent thread offers only its own
/// account's list, so none ("Account default" only) while that one is pending: never another account's.
pub(crate) fn thread_models(
    r: Option<&MachineResources>,
    account: Option<&str>,
    provider: Option<Provider>,
    per_account: bool,
) -> Vec<ModelInfo> {
    let Some(r) = r else { return Vec::new() };
    let own = (r.accounts.iter()).find(|a| Some(a.id.as_str()) == account);
    let lists_own = per_account
        && account.is_some()
        && matches!(provider, Some(Provider::Cursor | Provider::Antigravity));
    let models = match own.filter(|a| lists_own || !a.models.is_empty()) {
        Some(a) => &a.models,
        None if lists_own => return Vec::new(),
        None => match provider.and_then(|p| r.providers.iter().find(|i| i.kind == kind(p))) {
            Some(i) => &i.models,
            None => return Vec::new(),
        },
    };
    models.iter().map(info).collect()
}

/// Yes or no from the cached sign-in check; anything else (checking, not found, failed) is unknown.
pub(crate) fn signed_in(status: Option<&Status>) -> Option<bool> {
    match status? {
        Status::SignedIn(_) => Some(true),
        Status::SignedOut => Some(false),
        _ => None,
    }
}

/// While another machine watches this one: sign-in checks and the limit asks that are due, on the schedule this
/// machine's own Usage view keeps (never more often), so a machine nobody looks at still reports real values.
pub(crate) fn keep_fresh(
    accounts: &[Account],
    bins: &Bins,
    store: &crate::workspace::SharedStore,
    cx: &mut App,
) {
    refresh_logins(accounts, bins, cx);
    crate::workspace::usage_poll::ask_due(accounts, bins, store, cx);
}

/// How old a sign-in answer may get while another machine watches: the usage poll's cadence, not the 60 s an open
/// Settings page allows (each check runs the account's CLI).
const LOGIN_EVERY: Duration = Duration::from_secs(5 * 60);

/// The sign-in checks a watched machine runs.
fn refresh_logins(accounts: &[Account], bins: &Bins, cx: &mut App) {
    LoginStatus::shared(cx).update(cx, |l, cx| {
        l.refresh_older_than(accounts, bins, LOGIN_EVERY, cx)
    });
}

/// Keeps the daemon's resources current: built once now, then again every [`EVERY`] while another machine watches.
/// `claude` is the Claude CLI the app runs; the others come from their globals.
pub fn install(
    claude: PathBuf,
    store: Arc<Mutex<skyelab_store::Store>>,
    accounts_file: Option<PathBuf>,
    secret: Option<String>,
    cx: &mut App,
) {
    verify_machine(cx);
    let Some(resources) = cx
        .try_global::<crate::workspace::LocalBackend>()
        .and_then(|b| b.0.resources())
    else {
        return;
    };
    let bins = Bins {
        claude,
        codex: crate::workspace::github::codex_bin(cx),
        cursor: crate::workspace::github::cursor_bin(cx),
        antigravity: crate::workspace::github::antigravity_bin(cx),
    };
    let login = LoginStatus::shared(cx);
    cx.spawn(async move |cx| {
        let all = [&bins.claude, &bins.codex, &bins.cursor, &bins.antigravity].map(|b| b.clone());
        let versions = cx
            .background_spawn(
                async move { all.map(|b| skyelab_agent::agent_version(&b).ok()).to_vec() },
            )
            .await;
        let mut first = true;
        loop {
            let watched = resources.is_watched();
            if first || watched {
                first = false;
                let (shared, file) = (store.clone(), accounts_file.clone());
                let store = shared.clone();
                let read = cx
                    .background_spawn(async move {
                        // A file mid-save that doesn't parse keeps the last good set, never an empty one.
                        let config = match file.as_deref() {
                            Some(f) => skyelab_core::AccountsConfig::load(f).ok()?,
                            None => Default::default(),
                        };
                        let usage = crate::workspace::lock(&store)
                            .map(|s| {
                                config
                                    .accounts
                                    .iter()
                                    .map(|a| {
                                        crate::workspace::details_panel::account_usage(
                                            &s,
                                            a,
                                            &Default::default(),
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        let since = skyelab_store::usage::since(
                            crate::workspace::usage_page::today_start(),
                        );
                        let spend = (crate::workspace::lock(&store).ok())
                            .and_then(|s| s.usage_days(since).ok())
                            .unwrap_or_default();
                        Some((config, usage, spend))
                    })
                    .await;
                let Some((config, usage, spend)) = read else {
                    cx.background_executor().timer(EVERY).await;
                    continue;
                };
                let accounts = &config.accounts;
                let built = cx.update(|cx| {
                    if watched {
                        keep_fresh(accounts, &bins, &shared, cx);
                        let more = [
                            (skyelab_core::Provider::Codex, bins.codex.clone()),
                            (skyelab_core::Provider::Cursor, bins.cursor.clone()),
                            (
                                skyelab_core::Provider::Antigravity,
                                bins.antigravity.clone(),
                            ),
                        ];
                        crate::machine_models::discover(&config, more, cx);
                    }
                    let login = login.read(cx);
                    let codex = cx
                        .try_global::<crate::settings::KnownCodexModels>()
                        .map(|k| k.0.clone())
                        .unwrap_or_default();
                    let listed = crate::machine_models::KnownListed::get(cx);
                    build(&Inputs {
                        accounts,
                        listed: &listed,
                        signed_in: &|a| signed_in(login.get(a)),
                        usage: &usage,
                        spend: &spend,
                        versions: &versions,
                        codex_models: &codex,
                        now_ms: crate::ui::now_ms(),
                        secret: secret.as_deref(),
                    })
                });
                resources.set(built);
            }
            cx.background_executor().timer(EVERY).await;
        }
    })
    .detach();
}

/// Debug builds: `SKYELAB_VERIFY_MACHINE_RESOURCES=<file>`, a JSON `{"host": "<name>", "resources": {..}}`, shows that
/// machine as connected with those resources, so a live check needs no second machine.
fn verify_machine(cx: &mut App) {
    #[derive(serde::Deserialize)]
    struct Fake {
        host: String,
        resources: MachineResources,
    }
    let Some(path) =
        std::env::var_os("SKYELAB_VERIFY_MACHINE_RESOURCES").filter(|_| cfg!(debug_assertions))
    else {
        return;
    };
    let fake = std::fs::read(&path)
        .map_err(anyhow::Error::from)
        .and_then(|b| Ok(serde_json::from_slice::<Fake>(&b)?));
    match fake {
        Ok(fake) => crate::environment::Machines::shared(cx).update(cx, |m, cx| {
            let writer = gpui::EntityId::from(u64::MAX);
            m.put(&fake.host, writer, Some(fake.resources.bounded()), cx)
        }),
        Err(e) => eprintln!("SKYELAB_VERIFY_MACHINE_RESOURCES: {e:#}"),
    }
}

#[cfg(test)]
#[path = "machine_resources_test.rs"]
mod tests;
