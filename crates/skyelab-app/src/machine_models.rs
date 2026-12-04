//! Cursor's and Antigravity's models as this machine last listed them, for the machines it shares with (protocol
//! 1.9 resources) and for checking their picks (1.10). Their CLIs list models per account, so the list is the one a
//! composer here read last, or, while another machine watches, one read once per session through the first folder
//! bound to such an account (as Settings reads Codex's).

use gpui::{App, AppContext as _, Global};
use skyelab_agent::ModelInfo;
use skyelab_core::{AccountsConfig, Provider};
use std::path::PathBuf;

/// Empty: not listed (yet). `asked`: a listing ran this session, so the watch never runs another.
#[derive(Default, Clone)]
pub(crate) struct KnownListed {
    pub cursor: Vec<ModelInfo>,
    pub antigravity: Vec<ModelInfo>,
    asked: Vec<Provider>,
}
impl Global for KnownListed {}

impl KnownListed {
    pub(crate) fn get(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }

    /// `provider`'s models as `models` were just listed here.
    pub(crate) fn remember(provider: Provider, models: &[ModelInfo], cx: &mut App) {
        if models.is_empty() {
            return;
        }
        let mut known = Self::get(cx);
        match provider {
            Provider::Cursor => known.cursor = models.to_vec(),
            Provider::Antigravity => known.antigravity = models.to_vec(),
            Provider::Claude | Provider::Codex => return,
        }
        cx.set_global(known);
    }

    /// The models listed for `provider`, empty for one whose models are fixed or listed elsewhere.
    pub(crate) fn of(&self, provider: Provider) -> &[ModelInfo] {
        match provider {
            Provider::Cursor => &self.cursor,
            Provider::Antigravity => &self.antigravity,
            Provider::Claude | Provider::Codex => &[],
        }
    }
}

/// While another machine watches: lists Cursor's and Antigravity's models once each, under the first folder bound to
/// such an account, so a machine nobody opened a composer on still offers them.
pub(crate) fn discover(config: &AccountsConfig, bins: [(Provider, PathBuf); 2], cx: &mut App) {
    for (provider, bin) in bins {
        let mut known = KnownListed::get(cx);
        if known.asked.contains(&provider) || !known.of(provider).is_empty() {
            continue;
        }
        let found = config.bindings.iter().find_map(|b| {
            let account = config.resolve(&b.path)?;
            (account.provider == provider && b.path.is_dir())
                .then(|| (account.clone(), b.path.clone()))
        });
        let Some((account, dir)) = found else {
            continue;
        };
        known.asked.push(provider);
        cx.set_global(known);
        let config = config.clone();
        let task = cx.background_spawn(async move {
            match provider {
                Provider::Cursor => {
                    skyelab_agent::list_cursor_models(&bin, &config, &account, &dir)
                }
                _ => skyelab_agent::list_antigravity_models(&bin, &config, &account, &dir),
            }
        });
        cx.spawn(async move |cx| {
            if let Ok(models) = task.await {
                cx.update(|cx| KnownListed::remember(provider, &models, cx));
            }
        })
        .detach();
    }
}
