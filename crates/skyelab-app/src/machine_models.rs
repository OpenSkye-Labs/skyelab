//! Cursor's and Antigravity's models as this machine last listed them, for the machines it shares with (protocol
//! 1.9 resources) and for checking their picks (1.10). Their CLIs list models per account, so each account keeps its
//! own list: the one a composer here read last, or, while another machine watches, one read once through the first
//! folder bound to that account (as Settings reads Codex's). A pick is checked against its folder's account's list.

use gpui::{App, AppContext as _, Global};
use skyelab_agent::ModelInfo;
use skyelab_core::{AccountsConfig, Provider};
use std::path::PathBuf;

/// Each account's listed models (account id, provider, models). `asked`: accounts whose listing runs now or
/// answered, so the watch never runs a second one; a failed or empty listing is forgotten, so the next refresh retries.
#[derive(Default, Clone)]
pub(crate) struct KnownListed {
    lists: Vec<(String, Provider, Vec<ModelInfo>)>,
    asked: Vec<String>,
}
impl Global for KnownListed {}

impl KnownListed {
    pub(crate) fn get(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }

    /// Account `account`'s models of `provider` as just listed here; an empty list keeps the last good one.
    pub(crate) fn remember(account: &str, provider: Provider, models: &[ModelInfo], cx: &mut App) {
        let mut known = Self::get(cx);
        known.listed(account, provider, Ok(models.to_vec()));
        cx.set_global(known);
    }

    /// A listing of `account` ended: a nonempty list is kept, anything else lets the next refresh ask again.
    pub(crate) fn listed(
        &mut self,
        account: &str,
        provider: Provider,
        models: anyhow::Result<Vec<ModelInfo>>,
    ) {
        match models {
            Ok(models) if !models.is_empty() => {
                self.lists.retain(|(id, _, _)| id != account);
                self.lists.push((account.to_owned(), provider, models));
                if !self.asked.iter().any(|a| a == account) {
                    self.asked.push(account.to_owned());
                }
            }
            _ => self.asked.retain(|a| a != account),
        }
    }

    /// Every listed model of `provider`, each id once: what the resources offer for it.
    pub(crate) fn of(&self, provider: Provider) -> Vec<ModelInfo> {
        let mut out: Vec<ModelInfo> = Vec::new();
        for (_, p, models) in &self.lists {
            for m in models.iter().filter(|_| *p == provider) {
                if !out.iter().any(|o| o.id == m.id) {
                    out.push(m.clone());
                }
            }
        }
        out
    }

    /// The models every account of `provider` (`accounts`: all this machine has) offers: what any folder bound to
    /// one of them takes (a new thread's account isn't known to a client yet, and an older client reads only this
    /// list). Nothing while any of them has no list yet (pending or failed): its threads would refuse the others'.
    pub(crate) fn common(&self, provider: Provider, accounts: &[&str]) -> Vec<ModelInfo> {
        let list = |a: &&str| {
            self.lists
                .iter()
                .find(|(id, p, _)| id == a && *p == provider)
        };
        let Some(lists) = accounts.iter().map(list).collect::<Option<Vec<_>>>() else {
            return Vec::new();
        };
        let mut lists = lists.into_iter().map(|(_, _, m)| m);
        let Some(first) = lists.next() else {
            return Vec::new();
        };
        let rest: Vec<_> = lists.collect();
        (first.iter())
            .filter(|m| rest.iter().all(|l| l.iter().any(|o| o.id == m.id)))
            .cloned()
            .collect()
    }

    /// Only `account`'s list: what a pick for a folder bound to it is checked against.
    pub(crate) fn for_account(&self, account: &str) -> Self {
        Self {
            lists: self
                .lists
                .iter()
                .filter(|(id, _, _)| id == account)
                .cloned()
                .collect(),
            asked: Vec::new(),
        }
    }
}

/// While another machine watches: lists each Cursor and Antigravity account's models once, and Codex's once, under the
/// first folder bound to such an account, so a machine nobody opened a composer on still offers them.
pub(crate) fn discover(config: &AccountsConfig, bins: [(Provider, PathBuf); 3], cx: &mut App) {
    // Codex's list is one for the machine (Settings reads it the same way): listed once, then kept.
    let codex_known =
        (cx.try_global::<crate::settings::KnownCodexModels>()).is_some_and(|k| !k.0.is_empty());
    for (provider, bin) in bins {
        for account in config.accounts.iter().filter(|a| a.provider == provider) {
            let mut known = KnownListed::get(cx);
            if known.asked.contains(&account.id) || (provider == Provider::Codex && codex_known) {
                continue;
            }
            let folder = config.bindings.iter().find(|b| {
                b.path.is_dir()
                    && config
                        .default_for(&b.path)
                        .is_some_and(|a| a.id == account.id)
            });
            let Some(dir) = folder.map(|b| b.path.clone()) else {
                continue;
            };
            known.asked.push(account.id.clone());
            cx.set_global(known);
            let (config, account, bin) = (config.clone(), account.clone(), bin.clone());
            let task = cx.background_spawn(async move {
                let listed = match provider {
                    Provider::Cursor => {
                        skyelab_agent::list_cursor_models(&bin, &config, &account, &dir)
                    }
                    Provider::Codex => {
                        skyelab_agent::list_codex_models(&bin, &config, &account, &dir)
                    }
                    _ => skyelab_agent::list_antigravity_models(&bin, &config, &account, &dir),
                };
                (account.id, listed)
            });
            cx.spawn(async move |cx| {
                let (id, listed) = task.await;
                cx.update(|cx| {
                    if let (Provider::Codex, Ok(models)) = (provider, &listed) {
                        crate::settings::KnownCodexModels::remember(models, cx);
                    }
                    let mut known = KnownListed::get(cx);
                    known.listed(&id, provider, listed);
                    cx.set_global(known);
                });
            })
            .detach();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str) -> ModelInfo {
        ModelInfo {
            id: id.into(),
            label: id.into(),
            efforts: vec![],
            default_effort: None,
            is_default: false,
        }
    }

    #[test]
    fn each_account_keeps_its_own_list_and_a_failed_listing_is_asked_again() {
        let mut k = KnownListed::default();
        k.listed("a", Provider::Cursor, Ok(vec![model("auto"), model("gpt")]));
        k.listed(
            "b",
            Provider::Cursor,
            Ok(vec![model("auto"), model("sonnet")]),
        );
        let ids = |l: Vec<ModelInfo>| l.into_iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(ids(k.of(Provider::Cursor)), ["auto", "gpt", "sonnet"]);
        assert_eq!(ids(k.common(Provider::Cursor, &["a", "b"])), ["auto"]);
        // Account c's listing is pending: no named model is common to all three yet.
        assert!(k.common(Provider::Cursor, &["a", "b", "c"]).is_empty());
        assert_eq!(
            ids(k.for_account("b").of(Provider::Cursor)),
            ["auto", "sonnet"]
        );
        assert!(k.of(Provider::Antigravity).is_empty());
        // A failed or empty listing keeps no "asked" mark, so the next refresh lists again.
        k.asked.push("c".into());
        k.listed(
            "c",
            Provider::Antigravity,
            Err(anyhow::anyhow!("cli failed")),
        );
        assert!(!k.asked.contains(&"c".to_owned()));
        k.asked.push("c".into());
        k.listed("c", Provider::Antigravity, Ok(vec![]));
        assert!(!k.asked.contains(&"c".to_owned()));
        // An empty answer for a listed account keeps its last good list.
        k.listed("a", Provider::Cursor, Ok(vec![]));
        assert_eq!(
            ids(k.for_account("a").of(Provider::Cursor)),
            ["auto", "gpt"]
        );
    }

    /// A machine another one watches lists Codex's models up front, through its first Codex-bound folder, so a remote
    /// Codex draft offers them before Codex ever ran there.
    #[cfg(unix)] // the fake codex is a shell script
    #[gpui::test]
    fn a_watched_machine_lists_codex_models_up_front(cx: &mut gpui::TestAppContext) {
        use skyelab_core::{Account, Binding};
        cx.executor().allow_parking();
        let fake = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../skyelab-agent/tests/fixtures/fake-codex.sh");
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = std::fs::canonicalize(tmp.path()).expect("canonicalize");
        let project = root.join("demo");
        std::fs::create_dir_all(&project).expect("project dir");
        let mut config = AccountsConfig::default();
        let account = Account {
            id: "oai".into(),
            label: "OpenAI".into(),
            provider: Provider::Codex,
            config_dir: root.join(".codex-oai"),
            gh_config_dir: None,
            ssh_agent: false,
        };
        config.add_account(account).expect("add account");
        config
            .add_binding(Binding::new(project, "oai".into()))
            .expect("bind");
        let none = PathBuf::from("/nonexistent");
        cx.update(|cx| {
            let bins = [
                (Provider::Codex, fake),
                (Provider::Cursor, none.clone()),
                (Provider::Antigravity, none),
            ];
            discover(&config, bins, cx)
        });
        let deadline = std::time::Instant::now() + crate::test_wait::DEADLINE;
        while cx.update(|cx| {
            (cx.try_global::<crate::settings::KnownCodexModels>()).is_none_or(|k| k.0.is_empty())
        }) {
            assert!(std::time::Instant::now() < deadline, "codex never listed");
            cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
