//! A client's model, effort, mode and attachments for a start or follow-up here (protocol 1.10), checked against
//! what this machine offers for the folder's provider: the same lists its resources advertise (`machine_resources`).
//! Anything else is refused whole, before anything runs. The account is never the client's to pick: the folder's
//! binding here decides it.

use skyelab_agent::{Attachment, Mode, ModelInfo};
use skyelab_core::Provider;
use skyelab_protocol::TurnOptions;
use skyelab_store::ModelChoice;

/// What a checked [`TurnOptions`] changes on the thread.
#[derive(Debug, Default)]
pub(super) struct Checked {
    /// `None`: keep the thread's (or the project's) pick.
    pub pick: Option<ModelChoice>,
    pub mode: Option<Mode>,
    pub attachments: Vec<Attachment>,
}

/// `o` checked for an account of `provider`; `codex` is this machine's listed Codex models, `listed` its Cursor and
/// Antigravity ones. `Err` says what was refused.
pub(super) fn check(
    o: &TurnOptions,
    provider: Provider,
    codex: &[ModelInfo],
    listed: &crate::machine_models::KnownListed,
) -> Result<Checked, String> {
    let resources = crate::machine_resources::build(&crate::machine_resources::Inputs {
        accounts: &[],
        signed_in: &|_| None,
        usage: &[],
        spend: &[],
        versions: &[],
        codex_models: codex,
        listed,
        now_ms: 0,
        // No accounts are listed here: only the providers' lists are read.
        secret: None,
    });
    let kind = crate::machine_resources::kind(provider);
    let mut offered = resources
        .providers
        .into_iter()
        .find(|p| p.kind == kind)
        .unwrap_or_default();
    // `listed` is the folder's account's own list (Cursor, Antigravity): checked against that, not the common one.
    if matches!(provider, Provider::Cursor | Provider::Antigravity) {
        offered.models = listed
            .of(provider)
            .iter()
            .map(crate::machine_resources::option)
            .collect();
    }
    let model =
        match &o.model {
            Some(id) => Some(offered.models.iter().find(|m| m.id == *id).ok_or_else(|| {
                format!("{} has no model {id:?} on this machine", provider.label())
            })?),
            None => None,
        };
    if let Some(effort) = &o.effort {
        // With no model picked, any effort a listed model takes (Claude's are the same for every model).
        let takes = |m: &skyelab_protocol::ModelOption| m.efforts.contains(effort);
        let ok = match model {
            Some(m) => takes(m),
            None => offered.models.iter().any(takes),
        };
        if !ok {
            return Err(format!(
                "effort {effort:?} isn't offered for that model here"
            ));
        }
    }
    let mode = match o.mode.as_deref() {
        None => None,
        // Full access skips every check: it is turned on at this machine, never from another one.
        Some("bypass") => {
            return Err("full access can only be turned on at this machine".into());
        }
        Some(m) if offered.permission_modes.iter().any(|p| p == m) => Some(Mode::parse(m)),
        Some(m) => return Err(format!("permission mode {m:?} isn't offered here")),
    };
    // A branch name, nothing an option or a path could hide in; worktree creation resolves it as a commit there.
    if let Some(base) = &o.worktree_base {
        let shape = !base.is_empty()
            && base.len() <= skyelab_protocol::MAX_BRANCH_NAME
            && !base.starts_with('-')
            && !base.contains("..")
            && !base.chars().any(|c| c.is_control() || c.is_whitespace());
        if !shape || !o.worktree {
            return Err("that base branch isn't one a new worktree can start from".into());
        }
    }
    let attachments = o
        .decoded()?
        .into_iter()
        .map(|(name, bytes)| Attachment::new(name, bytes).map_err(|e| format!("{e:#}")))
        .collect::<Result<Vec<_>, _>>()?;
    let pick = (o.model.is_some() || o.effort.is_some()).then(|| ModelChoice {
        model: o.model.clone(),
        effort: o.effort.clone(),
    });
    Ok(Checked {
        pick,
        mode,
        attachments,
    })
}

impl super::ThreadView {
    /// A client's prompt or follow-up with its choices: refused whole when one isn't offered here, else the pick and
    /// mode go on the thread (as a pick here would) and the files go with this one message.
    pub(in crate::workspace) fn submit_remote_with(
        &mut self,
        text: &str,
        o: &TurnOptions,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Result<(), String> {
        if o.is_empty() {
            return self.submit_remote(text, window, cx);
        }
        if let Some(why) = skyelab_core::prompt::over_limit(text) {
            return Err(why);
        }
        let account = match &self.thread {
            Some(t) => self
                .config
                .thread_account(&self.cwd, Some(&t.account_id))
                .ok()
                .cloned(),
            None => self.config.default_for(&self.cwd).cloned(),
        };
        let Some(account) = account else {
            return Err(
                "this folder isn't bound to an account on this machine; bind it there first".into(),
            );
        };
        let codex = cx
            .try_global::<crate::settings::KnownCodexModels>()
            .map(|k| k.0.clone())
            .unwrap_or_default();
        // The folder's own account's list: another account of the same provider may offer other models.
        let listed = crate::machine_models::KnownListed::get(cx).for_account(&account.id);
        let checked = check(o, account.provider, &codex, &listed)?;
        if let Some(why) = crate::workspace::thread::composer::unfit(&account, &checked.attachments)
        {
            return Err(why);
        }
        if self.is_side_chat() && checked.mode.is_some_and(|m| m != skyelab_agent::Mode::Plan) {
            return Err(crate::workspace::side_chat::PLAN_ONLY.into());
        }
        // Put on the thread for this send only; kept once it was taken, so a refusal changes nothing here.
        let before = (
            self.composer.pick.clone(),
            self.composer.picked,
            self.mode,
            self.composer.attachments.len(),
        );
        let switched_from = self.switched_from.clone();
        if let Some(pick) = &checked.pick {
            // As a pick here does: the next prompt stores the switch from what the last turn ran on.
            if self.thread.is_some() && self.switched_from.is_none() {
                self.switched_from = Some(self.composer.pick.clone());
            }
            self.composer.pick = pick.clone();
            self.composer.picked = true;
        }
        if let Some(mode) = checked.mode {
            self.mode = mode;
        }
        self.composer.external_attachments = checked.attachments;
        // A new thread's own worktree (1.12), as the checkout menu here picks it; a follow-up keeps its folder.
        let worktree = self.wt.use_worktree;
        let base = self.branch_picker.read(cx).base.clone();
        if o.worktree && self.thread.is_none() {
            self.wt.use_worktree = true;
            // "From <branch>" there: the launch starts the new worktree from it.
            let picked = o.worktree_base.clone();
            self.branch_picker.update(cx, |p, _| p.base = picked);
        }
        let sent = self.submit_remote(text, window, cx);
        if sent.is_err() {
            self.wt.use_worktree = worktree;
            self.branch_picker.update(cx, |p, _| p.base = base);
        }
        // Files of a refused message never ride along with a later one, nor stay in this machine's composer (a
        // refused resume puts back what it took).
        self.composer.external_attachments.clear();
        self.composer.attachments.truncate(before.3);
        match &sent {
            Ok(()) => {
                // The thread's pick, never this machine's default for the project's new threads.
                if let Some(pick) = checked.pick {
                    self.apply_pick(pick, false, cx);
                }
                if checked.mode.is_some() {
                    self.write_mode(cx);
                }
            }
            Err(_) => {
                (self.composer.pick, self.composer.picked, self.mode) =
                    (before.0, before.1, before.2);
                self.switched_from = switched_from;
            }
        }
        sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skyelab_protocol::WireAttachment;

    fn opts(model: Option<&str>, effort: Option<&str>, mode: Option<&str>) -> TurnOptions {
        TurnOptions {
            worktree_base: None,
            model: model.map(Into::into),
            effort: effort.map(Into::into),
            mode: mode.map(Into::into),
            attachments: vec![],
            worktree: false,
        }
    }

    #[test]
    fn a_listed_claude_model_effort_and_mode_pass() {
        let (id, _) = skyelab_agent::CLAUDE_MODELS[0];
        let effort = skyelab_agent::CLAUDE_EFFORTS[0];
        let c = check(
            &opts(Some(id), Some(effort), Some("plan")),
            Provider::Claude,
            &[],
            &Default::default(),
        )
        .expect("ok");
        assert_eq!(
            c.pick,
            Some(ModelChoice {
                model: Some(id.into()),
                effort: Some(effort.into())
            })
        );
        assert_eq!(c.mode, Some(Mode::Plan));
    }

    #[test]
    fn anything_not_offered_here_is_refused() {
        assert!(
            check(
                &opts(Some("gpt-9"), None, None),
                Provider::Claude,
                &[],
                &Default::default()
            )
            .is_err()
        );
        let (id, _) = skyelab_agent::CLAUDE_MODELS[0];
        assert!(
            check(
                &opts(Some(id), Some("ludicrous"), None),
                Provider::Claude,
                &[],
                &Default::default()
            )
            .is_err()
        );
        assert!(
            check(
                &opts(None, None, Some("yolo")),
                Provider::Claude,
                &[],
                &Default::default()
            )
            .is_err()
        );
        // Codex lists only what this machine listed.
        assert!(
            check(
                &opts(Some(id), None, None),
                Provider::Codex,
                &[],
                &Default::default()
            )
            .is_err()
        );
        let gpt = ModelInfo {
            id: "gpt-5".into(),
            label: "GPT-5".into(),
            efforts: vec![],
            default_effort: None,
            is_default: false,
        };
        assert!(
            check(
                &opts(Some("gpt-5"), None, None),
                Provider::Codex,
                &[gpt],
                &Default::default()
            )
            .is_ok()
        );
    }

    #[test]
    fn full_access_is_never_turned_on_from_another_machine() {
        let err = check(
            &opts(None, None, Some("bypass")),
            Provider::Claude,
            &[],
            &Default::default(),
        )
        .expect_err("refused");
        assert!(err.contains("full access"), "{err}");
    }

    #[test]
    fn attachments_go_through_the_agent_checks() {
        let text = TurnOptions {
            attachments: vec![WireAttachment::new("notes.txt", b"hello")],
            ..Default::default()
        };
        let c =
            check(&text, Provider::Claude, &[], &Default::default()).expect("a text file passes");
        assert_eq!(c.attachments[0].name, "notes.txt");
        assert_eq!(c.pick, None, "no pick keeps the thread's");
        let binary = TurnOptions {
            attachments: vec![WireAttachment::new("a.bin", &[0, 159, 146, 150, 0, 1])],
            ..Default::default()
        };
        assert!(check(&binary, Provider::Claude, &[], &Default::default()).is_err());
    }

    /// Cursor's and Antigravity's models are offered once listed here: a listed pick passes, an unlisted one doesn't.
    #[test]
    fn a_listed_cursor_model_passes_and_an_unlisted_one_is_refused() {
        let auto = ModelInfo {
            id: "auto".into(),
            label: "Auto".into(),
            efforts: vec![],
            default_effort: None,
            is_default: true,
        };
        let mut listed = crate::machine_models::KnownListed::default();
        listed.listed("work", Provider::Cursor, Ok(vec![auto]));
        assert!(
            check(
                &opts(Some("auto"), None, None),
                Provider::Cursor,
                &[],
                &listed
            )
            .is_ok()
        );
        assert!(
            check(
                &opts(Some("gpt-9"), None, None),
                Provider::Cursor,
                &[],
                &listed
            )
            .is_err()
        );
        let none = Default::default();
        assert!(
            check(
                &opts(Some("auto"), None, None),
                Provider::Cursor,
                &[],
                &none
            )
            .is_err()
        );
    }

    /// A new worktree's base is a plain branch name, and only with a new worktree.
    #[test]
    fn a_worktree_base_is_a_branch_name_with_a_new_worktree() {
        let with = |base: &str, worktree: bool| TurnOptions {
            worktree,
            worktree_base: Some(base.into()),
            ..Default::default()
        };
        let none = Default::default();
        assert!(check(&with("feature/x", true), Provider::Claude, &[], &none).is_ok());
        for bad in ["-D", "a..b", "a b", "", "x\n"] {
            assert!(
                check(&with(bad, true), Provider::Claude, &[], &none).is_err(),
                "{bad:?}"
            );
        }
        assert!(
            check(&with("main", false), Provider::Claude, &[], &none).is_err(),
            "no worktree, no base"
        );
    }
}
