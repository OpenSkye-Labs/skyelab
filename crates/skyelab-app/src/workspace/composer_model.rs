//! What the composer's model chip names: the model that will run, never a bare "default" (T3's "Opus 5.5 High").

use super::composer_menu::MenuKind;
use super::composer_picker::effort_label;
use super::lock;
use crate::workspace::thread::ThreadView;
use gpui::{AppContext as _, Context, SharedString};
use skyelab_agent::{CLAUDE_MODELS, ModelInfo, model_label};
use skyelab_core::Provider;
use skyelab_store::ModelChoice;

impl ThreadView {
    /// Picks a model and effort: kept on the thread, remembered as the project's default for new threads, and
    /// handed to a running agent.
    pub(in crate::workspace) fn pick_model(&mut self, pick: ModelChoice, cx: &mut Context<Self>) {
        self.apply_pick(pick, true, cx);
    }

    /// [`Self::pick_model`]; `for_project`: also remembered as the project's default for new threads.
    pub(in crate::workspace) fn apply_pick(
        &mut self,
        pick: ModelChoice,
        for_project: bool,
        cx: &mut Context<Self>,
    ) {
        let before = std::mem::replace(&mut self.composer.pick, pick.clone());
        self.composer.picked = true;
        self.close_picker(cx);
        // Another machine's thread: the pick goes with each send; this machine's store has no row for it.
        if self.remote.is_some() {
            return cx.notify();
        }
        if self.thread.is_some() && self.switched_from.is_none() {
            self.switched_from = Some(before);
        }
        let (store, thread, project) = (
            self.backend.store.clone(),
            self.thread.as_ref().map(|t| t.id),
            self.project_id,
        );
        let session = self.session.clone();
        // Two quick picks save in two tasks that may run out of order: only the newest writes.
        let latest = self.composer.pick_gen.clone();
        let this_pick = latest.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        self.in_background(cx, move || {
            {
                let s = lock(&store)?;
                if latest.load(std::sync::atomic::Ordering::SeqCst) != this_pick {
                    return Ok(());
                }
                if let Some(id) = thread {
                    s.set_thread_model(id, &pick)?;
                }
                if for_project {
                    s.set_project_model(project, &pick)?;
                }
            }
            if let Some(session) = session {
                let mut session = lock(&session)?;
                // Checked again under this lock: a newer pick may have reached the agent since the store write.
                if latest.load(std::sync::atomic::Ordering::SeqCst) == this_pick {
                    session.set_model(pick.model.as_deref(), pick.effort.as_deref())?;
                }
            }
            Ok(())
        });
        cx.notify();
    }

    /// The chip's label ("Opus 5.5 High") and whether it names the account's default rather than a pick. `compact`
    /// leaves the effort out.
    pub(in crate::workspace) fn chip_label(&self, compact: bool) -> (String, bool) {
        let c = &self.composer;
        if let Some(set) = c.compare.as_ref().filter(|s| s.models.len() > 1) {
            return (format!("{} models", set.models.len()), false);
        }
        let (model, default) = match c.pick.model.as_deref() {
            Some(id) => (self.pick_name(id), false),
            None => (self.default_model_name(), true),
        };
        match &c.pick.effort {
            Some(e) if !compact => (format!("{model} {}", effort_label(e)), default),
            _ => (model, default),
        }
    }

    /// The model the account runs with no pick: what this thread's last run on the default reported, else the account's own config,
    /// else what another thread's run on this account's default reported this session, else Codex's listed default,
    /// else "Claude default" / "Codex default".
    pub(in crate::workspace) fn default_model_name(&self) -> String {
        let c = &self.composer;
        let listed = self.listed();
        let account = c.account_model.as_deref();
        // A run's model names the default only if that run had no pick. A replayed one (pick unknown) must at least
        // match the account's own default.
        // shortcut: a replayed run under a since-cleared pick still names it when the account sets no model; store
        // each run's pick with its init line if that matters.
        let reported = c
            .reported_model
            .as_deref()
            .filter(|r| match &c.reported_pick {
                Some(pick) => pick.is_none(),
                None => account.is_none_or(|a| *r == a || r.starts_with(&format!("claude-{a}-"))),
            });
        reported
            .or(account)
            .or(c.last_default.as_deref())
            .map(|id| label_for(id, listed))
            .or_else(|| {
                listed?
                    .iter()
                    .find(|m| m.is_default)
                    .map(|m| m.label.clone())
            })
            .unwrap_or_else(|| match self.shown_provider() {
                Some(Provider::Codex) => "Codex default".into(),
                Some(Provider::Cursor) => "Cursor default".into(),
                Some(Provider::Antigravity) => "Antigravity default".into(),
                _ => "Claude default".into(),
            })
    }

    /// Keeps the model an agent's init line reports, so the chip names what actually ran. `live`: it arrived now, so
    /// the pick it ran under is the current one; a replayed one's pick is unknown.
    pub(in crate::workspace) fn note_model(
        &mut self,
        record: &crate::workspace::thread_model::Record,
        live: bool,
    ) {
        if let crate::workspace::thread_model::Record::Agent(skyelab_agent::Event::Init {
            model,
            ..
        }) = record
            && !model.is_empty()
        {
            self.composer.reported_model = Some(model.clone());
            self.composer.reported_pick = live.then(|| self.composer.pick.model.clone());
        }
    }

    /// A live run on the account's default named its model: later new threads of this account start from it.
    pub(in crate::workspace) fn remember_default_model(
        &self,
        record: &crate::workspace::thread_model::Record,
        cx: &mut gpui::App,
    ) {
        use crate::workspace::thread_model::Record;
        if !matches!(record, Record::Agent(skyelab_agent::Event::Init { .. })) {
            return;
        }
        let c = &self.composer;
        if let (Some(model), Some(None), Some(account)) = (
            c.reported_model.clone(),
            c.reported_pick.clone(),
            self.composer_account(),
        ) {
            cx.default_global::<DefaultModels>()
                .0
                .insert(account.id, model);
        }
    }

    /// A prompt is about to be shown and stored: if the pick changed since the last turn, the switch goes first (held,
    /// so the store writes it ahead of the prompt).
    pub(in crate::workspace) fn note_switch(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(from) = self.switched_from.take() else {
            return;
        };
        let named = |c: &ModelChoice| skyelab_agent::ModelPick {
            model: c
                .model
                .as_deref()
                .map_or_else(|| self.default_model_name(), |id| self.pick_name(id)),
            effort: c.effort.as_deref().map(effort_label),
        };
        let (from, to) = (named(&from), named(&self.composer.pick));
        // Picks that name the same model and effort (an alias and the default it resolves to) changed nothing shown.
        if from == to {
            return;
        }
        let divider = skyelab_agent::Divider::ModelSwitch { from, to };
        let record =
            crate::workspace::thread_model::Record::Agent(skyelab_agent::Event::Divider(divider));
        self.hold_unsaved(record.clone());
        self.push(&record, cx);
    }

    /// A picked model's name. An alias pick (`opus`) names the version a run on that same pick reported.
    fn pick_name(&self, id: &str) -> String {
        let c = &self.composer;
        let ran_on_it = c.reported_pick.as_ref().and_then(Option::as_deref) == Some(id);
        match c.reported_model.as_deref() {
            Some(r)
                if ran_on_it
                    && CLAUDE_MODELS.iter().any(|(alias, _)| *alias == id)
                    && r.starts_with(&format!("claude-{id}-")) =>
            {
                model_label(r)
            }
            _ => label_for(id, self.listed()),
        }
    }

    /// The `@` menu's model rows: the picker's models for the thread's provider (Codex's once listed), none when
    /// the composer has no account.
    pub(in crate::workspace) fn mention_models(&self) -> Vec<super::composer_menu::MenuItem> {
        let Some(provider) = self.composer_account().map(|a| a.provider) else {
            return Vec::new();
        };
        let models: Vec<(String, String)> = match provider {
            Provider::Codex | Provider::Cursor | Provider::Antigravity => self
                .listed()
                .unwrap_or_default()
                .iter()
                .map(|m| (m.id.clone(), m.label.clone()))
                .collect(),
            Provider::Claude => CLAUDE_MODELS
                .iter()
                .map(|(id, label)| ((*id).to_owned(), (*label).to_owned()))
                .collect(),
        };
        super::composer_menu::model_items(&models, provider)
    }

    /// A `model:<provider>/<id>` mention's display name, as the `@` menu showed it.
    pub(in crate::workspace) fn mention_model_name(&self, provider: &str, id: &str) -> String {
        match provider {
            "claude" => CLAUDE_MODELS
                .iter()
                .find(|(alias, _)| *alias == id)
                .map_or_else(|| model_label(id), |(_, label)| (*label).to_owned()),
            _ => label_for(id, self.listed()),
        }
    }

    /// The provider the composer shows: the account's here, or a remote thread's on its machine.
    pub(in crate::workspace) fn shown_provider(&self) -> Option<Provider> {
        match &self.remote {
            Some(r) => r.provider,
            None => self.composer_account().map(|a| a.provider),
        }
    }

    pub(super) fn listed(&self) -> Option<&[ModelInfo]> {
        if let Some(r) = &self.remote {
            return Some(&r.models);
        }
        let list = match self.composer_account().map(|a| a.provider) {
            Some(Provider::Cursor) => self.composer.cursor_models.as_ref(),
            Some(Provider::Antigravity) => self.composer.antigravity_models.as_ref(),
            _ => self.composer.codex_models.as_ref(),
        };
        Some(list?.as_ref().ok()?.as_slice())
    }

    /// Reads the account's default model from its config dir (the model field only, off the UI thread). A Codex,
    /// Cursor or Antigravity account that sets none lists its models, whose default entry names it.
    pub(in crate::workspace) fn load_account_model(&mut self, cx: &mut Context<Self>) {
        let Some(account) = self.composer_account() else {
            return;
        };
        let provider = account.provider;
        self.composer.last_default = cx
            .try_global::<DefaultModels>()
            .and_then(|d| d.0.get(&account.id).cloned());
        // Nothing reported this session: the newest stored run on the default names it (a relaunch).
        let store = self
            .composer
            .last_default
            .is_none()
            .then(|| self.backend.store.clone());
        let task = cx.background_spawn(async move {
            let stored = store.and_then(|store| {
                lock(&store)
                    .ok()?
                    .last_default_model(&account.id)
                    .ok()
                    .flatten()
            });
            (skyelab_agent::account_default_model(&account), stored)
        });
        cx.spawn(async move |this, cx| {
            let (model, stored) = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.composer.last_default.is_none() {
                    this.composer.last_default = stored;
                }
                if model.is_none() {
                    match provider {
                        Provider::Codex => this.list_codex_models(cx),
                        Provider::Cursor => this.list_cursor_models(cx),
                        Provider::Antigravity => this.list_antigravity_models(cx),
                        Provider::Claude => {}
                    }
                }
                this.composer.account_model = model;
                cx.notify();
            });
        })
        .detach();
    }

    /// Lists a Cursor account's models once per tab (the picker and the chip both read them).
    pub(in crate::workspace) fn list_cursor_models(&mut self, cx: &mut Context<Self>) {
        let cursor = self
            .composer_account()
            .filter(|a| a.provider == Provider::Cursor);
        let (None, Some(account)) = (&self.composer.cursor_models, cursor) else {
            return;
        };
        self.composer.cursor_models = Some(Ok(Vec::new())); // loading
        let id = account.id.clone();
        let (bin, config, cwd) = (
            crate::workspace::github::cursor_bin(cx),
            self.config.clone(),
            self.cwd.clone(),
        );
        let task = cx.background_spawn(async move {
            skyelab_agent::list_cursor_models(&bin, &config, &account, &cwd)
                .map_err(|e| SharedString::from(format!("{e:#}")))
        });
        cx.spawn(async move |this, cx| {
            let listed = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(models) = &listed {
                    crate::machine_models::KnownListed::remember(&id, Provider::Cursor, models, cx);
                }
                this.composer.cursor_models = Some(listed);
                this.highlight_current(cx);
                if this
                    .composer
                    .menu
                    .as_ref()
                    .is_some_and(|m| m.kind == MenuKind::Files)
                {
                    this.load_menu_items(MenuKind::Files, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Lists a Codex account's models once per tab (the picker and the chip both read them).
    pub(in crate::workspace) fn list_codex_models(&mut self, cx: &mut Context<Self>) {
        let codex = self
            .composer_account()
            .filter(|a| a.provider == Provider::Codex);
        let (None, Some(account)) = (&self.composer.codex_models, codex) else {
            return;
        };
        self.composer.codex_models = Some(Ok(Vec::new())); // loading
        let (bin, config, cwd) = (
            crate::workspace::github::codex_bin(cx),
            self.config.clone(),
            self.cwd.clone(),
        );
        let task = cx.background_spawn(async move {
            skyelab_agent::list_codex_models(&bin, &config, &account, &cwd)
                .map_err(|e| SharedString::from(format!("{e:#}")))
        });
        cx.spawn(async move |this, cx| {
            let listed = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(models) = &listed {
                    crate::settings::KnownCodexModels::remember(models, cx);
                }
                this.composer.codex_models = Some(listed);
                this.highlight_current(cx); // an open picker's rows just arrived
                if this
                    .composer
                    .menu
                    .as_ref()
                    .is_some_and(|m| m.kind == MenuKind::Files)
                {
                    this.load_menu_items(MenuKind::Files, cx); // the `@` menu's model rows
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Lists an Antigravity account's models once per tab (the picker and the chip both read them).
    pub(in crate::workspace) fn list_antigravity_models(&mut self, cx: &mut Context<Self>) {
        let agy = self
            .composer_account()
            .filter(|a| a.provider == Provider::Antigravity);
        let (None, Some(account)) = (&self.composer.antigravity_models, agy) else {
            return;
        };
        self.composer.antigravity_models = Some(Ok(Vec::new())); // loading
        let id = account.id.clone();
        let (bin, config, cwd) = (
            crate::workspace::github::antigravity_bin(cx),
            self.config.clone(),
            self.cwd.clone(),
        );
        let task = cx.background_spawn(async move {
            skyelab_agent::list_antigravity_models(&bin, &config, &account, &cwd)
                .map_err(|e| SharedString::from(format!("{e:#}")))
        });
        cx.spawn(async move |this, cx| {
            let listed = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(models) = &listed {
                    crate::machine_models::KnownListed::remember(
                        &id,
                        Provider::Antigravity,
                        models,
                        cx,
                    );
                }
                this.composer.antigravity_models = Some(listed);
                this.highlight_current(cx);
                if this
                    .composer
                    .menu
                    .as_ref()
                    .is_some_and(|m| m.kind == MenuKind::Files)
                {
                    this.load_menu_items(MenuKind::Files, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

/// A listed model's own label, else its id as people say it.
fn label_for(id: &str, listed: Option<&[ModelInfo]>) -> String {
    listed
        .and_then(|l| l.iter().find(|m| m.id == id))
        .map_or_else(|| model_label(id), |m| m.label.clone())
}

/// Per account id, the model its agent last reported running with no pick, this session.
#[derive(Default)]
struct DefaultModels(std::collections::HashMap<String, String>);
impl gpui::Global for DefaultModels {}
