//! Settings → Chat (what new threads start with, app-wide or for one project) and Diffs & pull requests. A thread's
//! own pick still wins.

use super::Settings;
use super::widgets::{section, setting};
use crate::ui::Switch;
use crate::ui::TextField;
use crate::ui::{h_flex, v_flex};
use crate::workspace::thread_extras::prefs;
use gpui::{AnyElement, Context, div, prelude::*};
use skyelab_agent::{CLAUDE_EFFORTS, CLAUDE_MODELS, Mode};
use skyelab_core::thread_defaults::ThreadField;
use skyelab_core::{DiffSettings, FollowUp, Provider, SendShortcut, ThreadSettings};
use std::rc::Rc;

/// The permission modes a new thread may start in, in the composer's order. Unset shows the first: Ask, the default.
pub(super) fn mode_options() -> Vec<(Option<String>, String)> {
    Mode::ALL
        .iter()
        .map(|m| {
            let label = crate::workspace::scheduled::ScheduledPage::mode_label(*m);
            (Some(m.as_str().to_owned()), label.to_owned())
        })
        .collect()
}

/// Codex's reasoning efforts (its models list theirs; these are the common ones).
const CODEX_EFFORTS: [&str; 4] = ["low", "medium", "high", "xhigh"];
/// Antigravity's thinking efforts (models expose `thought_level` options; these are the common ones).
const ANTIGRAVITY_EFFORTS: [&str; 3] = ["low", "medium", "high"];

/// Settings → Diffs & pull requests' fetch intervals, in minutes.
const FETCH_CHOICES: [(u32, &str); 5] = [
    (0, "Off"),
    (1, "Every minute"),
    (5, "Every 5 minutes"),
    (15, "Every 15 minutes"),
    (30, "Every 30 minutes"),
];

/// A model or effort name safe on a command line, as the agent layer checks it at launch.
fn valid_name(v: &str) -> bool {
    !v.starts_with('-')
        && v.len() <= 128
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:[]/".contains(c))
}

/// As the composer's picker names efforts (`composer_picker::effort_label`).
fn effort_label(s: &str) -> String {
    if s == "xhigh" {
        return "Extra High".into();
    }
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

impl Settings {
    /// Applies `change` to the new-thread settings (Chat, Diffs, Worktrees) and saves it; a failed save shows on the page.
    pub(super) fn set_threads(
        &mut self,
        change: impl Fn(&mut ThreadSettings) + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let save = prefs::edit(change, cx);
        cx.spawn(async move |this, cx| {
            let failed = save
                .await
                .err()
                .map(|e| format!("Saving the thread settings failed: {e:#}"));
            let _ = this.update(cx, |this, cx| {
                this.threads_error = failed;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The Codex model field was left or confirmed: save it (empty is the account's default).
    pub(super) fn save_codex_model(&mut self, cx: &mut Context<Self>) {
        let typed = self.codex_model_input.read(cx).value().trim().to_string();
        if !valid_name(&typed) {
            self.threads_error = Some(format!("\"{typed}\" isn't a model name."));
            return cx.notify();
        }
        let model = (!typed.is_empty()).then_some(typed);
        if self.shown_field(ThreadField::CodexModel, cx) != model {
            self.set_shown_field(ThreadField::CodexModel, model, cx);
        }
    }

    /// The Cursor model field was left or confirmed: save it (empty is the account's default).
    pub(crate) fn save_cursor_model(&mut self, cx: &mut Context<Self>) {
        let typed = self.cursor_model_input.read(cx).value().trim().to_string();
        if !valid_name(&typed) {
            self.threads_error = Some(format!("\"{typed}\" isn't a model name."));
            return cx.notify();
        }
        let model = (!typed.is_empty()).then_some(typed);
        if self.shown_field(ThreadField::CursorModel, cx) != model {
            self.set_shown_field(ThreadField::CursorModel, model, cx);
        }
    }

    /// The Antigravity model field was left or confirmed: save it (empty is the account's default).
    pub(super) fn save_antigravity_model(&mut self, cx: &mut Context<Self>) {
        let typed = self
            .antigravity_model_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if !valid_name(&typed) {
            self.threads_error = Some(format!("\"{typed}\" isn't a model name."));
            return cx.notify();
        }
        let model = (!typed.is_empty()).then_some(typed);
        if self.shown_field(ThreadField::AntigravityModel, cx) != model {
            self.set_shown_field(ThreadField::AntigravityModel, model, cx);
        }
    }

    pub(super) fn render_chat(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = prefs::get(cx);
        let modes = mode_options();
        let claude_models: Vec<(Option<String>, String)> =
            std::iter::once((None, "Default model".to_owned()))
                .chain(
                    CLAUDE_MODELS
                        .iter()
                        .map(|(id, l)| (Some((*id).to_owned()), (*l).to_owned())),
                )
                .collect();
        let efforts = |list: &[&str]| -> Vec<(Option<String>, String)> {
            std::iter::once((None, "Default effort".to_owned()))
                .chain(
                    list.iter()
                        .map(|e| (Some((*e).to_owned()), effort_label(e))),
                )
                .collect()
        };
        // A provider's row shows only when an account uses it (T3 lists only the providers you have).
        let has = |p: Provider| self.config.accounts.iter().any(|a| a.provider == p);
        let defaults = [
            Some(setting(
                true,
                "Default permissions",
                "What a new thread's agent may do without asking. Ask has it ask before anything its rules don't allow; pick Full access to let it run any command or edit unasked.",
                self.field_choice("threads-mode", "Default permissions", ThreadField::PermissionMode, modes, cx),
                cx,
            )),
            has(Provider::Claude).then(|| setting(
                false,
                "Claude model",
                if self.scope.is_some() {
                    "For this project's new Claude threads, over the last model picked in it."
                } else {
                    "For new Claude threads in a project that hasn't picked one yet."
                },
                h_flex()
                    .gap_2()
                    .child(self.field_choice(
                        "threads-claude-model",
                        "Claude model",
                        ThreadField::ClaudeModel,
                        claude_models,
                        cx,
                    ))
                    .child(self.field_choice(
                        "threads-claude-effort",
                        "Claude effort",
                        ThreadField::ClaudeEffort,
                        efforts(CLAUDE_EFFORTS),
                        cx,
                    )),
                cx,
            )),
            has(Provider::Codex).then(|| setting(
                false,
                "Codex model",
                if self.scope.is_some() {
                    "The model for this project's new Codex threads (Inherit: All projects'), and its reasoning effort."
                } else {
                    "The model for new Codex threads (Default: the account's), and its reasoning effort."
                },
                h_flex()
                    .gap_2()
                    .child(self.codex_model_control(cx))
                    .child(self.field_choice(
                        "threads-codex-effort",
                        "Codex effort",
                        ThreadField::CodexEffort,
                        efforts(&CODEX_EFFORTS),
                        cx,
                    )),
                cx,
            )),
            has(Provider::Cursor).then(|| setting(
                false,
                "Cursor model",
                if self.scope.is_some() {
                    "A Cursor model id (empty: inherit All projects')."
                } else {
                    "A Cursor model id (empty: the account's default)."
                },
                div().w(gpui::px(160.)).child(
                    TextField::new(&self.cursor_model_input)
                        .small()
                        .accessibility_label("Cursor model id"),
                ),
                cx,
            )),
            has(Provider::Antigravity).then(|| setting(
                false,
                "Antigravity model",
                if self.scope.is_some() {
                    "An Antigravity model id (empty: inherit All projects'), and its thinking effort."
                } else {
                    "An Antigravity model id (empty: the account's default), and its thinking effort."
                },
                h_flex()
                    .gap_2()
                    .child(
                        div().w(gpui::px(160.)).child(
                            TextField::new(&self.antigravity_model_input)
                                .small()
                                .accessibility_label("Antigravity model id"),
                        ),
                    )
                    .child(self.field_choice(
                        "threads-antigravity-effort",
                        "Antigravity effort",
                        ThreadField::AntigravityEffort,
                        efforts(&ANTIGRAVITY_EFFORTS),
                        cx,
                    )),
                cx,
            )),
        ];
        let titles = [setting(
            true,
            "Generate thread titles",
            "After a thread's first reply, its own account's agent names it in a few words. Rename or \
             regenerate from the thread menu any time.",
            Switch::new("threads-titles")
                .checked(t.generate_titles)
                .accessibility_label("Generate thread titles")
                .on_click(cx.listener(|this, on: &bool, _, cx| {
                    let on = *on;
                    this.set_threads(move |t| t.generate_titles = on, cx)
                })),
            cx,
        )];
        let composer = [
            setting(
                true,
                "Send shortcut",
                "Choose when Enter sends a prompt or inserts a new line. Shift+Enter always inserts one.",
                self.send_shortcut_choice(t.send_shortcut, cx),
                cx,
            ),
            setting(
                true,
                "Follow-up behavior",
                "What a message sent while the agent works does: queue it for after the turn, or steer the turn with it. \
             Cmd/Ctrl+Enter does the other.",
                self.follow_up_choice(t.follow_up, cx),
                cx,
            ),
        ];
        v_flex()
            .gap_8()
            .child(section(
                "New threads",
                "What a new thread starts with. A thread's own pick always wins.",
                defaults.into_iter().flatten(),
                cx,
            ))
            // A project picked: its own "Allow for this project" rules under the folder's account.
            .when_some(self.rules.clone().filter(|_| self.scope.is_some()), |d, rules| {
                d.child(section(
                    "Permission rules",
                    "Saved with Allow for this project on an approval. SkyeLab allows a matching ask for this \
                     project's agent under its bound account; never written to the repo.",
                    [rules.into_any_element()],
                    cx,
                ))
            })
            // App-wide only: a project picked shows just what it can override.
            .when(self.scope.is_none(), |d| {
                d.child(section(
                    "Composer",
                    "How the prompt box sends.",
                    composer,
                    cx,
                ))
                .child(section(
                    "Titles",
                    "How threads get their names.",
                    titles,
                    cx,
                ))
                .child(self.render_visual_replies(cx))
            })
            .into_any_element()
    }

    /// Settings → Chat's send shortcut menu (T3's three choices).
    fn send_shortcut_choice(&self, now: SendShortcut, cx: &Context<Self>) -> AnyElement {
        let m = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl"
        };
        let choices = [
            (SendShortcut::Enter, "Enter".to_owned()),
            (
                SendShortcut::ModEnterMultiline,
                format!("{m} + Enter for multiline prompts"),
            ),
            (SendShortcut::ModEnter, format!("{m} + Enter always")),
        ];
        let key = |v: SendShortcut| Some(format!("{v:?}"));
        let label = choices
            .iter()
            .find(|(v, _)| *v == now)
            .map(|(_, l)| l.clone())
            .unwrap_or_default();
        let options = choices.iter().map(|(v, l)| (key(*v), l.clone())).collect();
        let pick: super::project_scope::Pick = Rc::new(move |this, picked, cx| {
            if let Some((v, _)) = choices.iter().find(|(v, _)| key(*v) == picked) {
                let v = *v;
                this.set_threads(move |t| t.send_shortcut = v, cx);
            }
        });
        let shown = ("Send shortcut", label);
        self.dropdown("chat-send-shortcut", shown, key(now), options, pick, cx)
    }

    /// Settings → Chat's follow-up behavior menu (T3's Queue or Steer).
    fn follow_up_choice(&self, now: FollowUp, cx: &Context<Self>) -> AnyElement {
        let choices = [(FollowUp::Queue, "Queue"), (FollowUp::Steer, "Steer")];
        let key = |v: FollowUp| Some(format!("{v:?}"));
        let label = choices
            .iter()
            .find(|(v, _)| *v == now)
            .map_or("", |(_, l)| l);
        let options = choices
            .iter()
            .map(|(v, l)| (key(*v), (*l).to_owned()))
            .collect();
        let pick: super::project_scope::Pick = Rc::new(move |this, picked, cx| {
            if let Some((v, _)) = choices.iter().find(|(v, _)| key(*v) == picked) {
                let v = *v;
                this.set_threads(move |t| t.follow_up = v, cx);
            }
        });
        let shown = ("Follow-up behavior", label.to_owned());
        self.dropdown("chat-follow-up", shown, key(now), options, pick, cx)
    }

    pub(super) fn render_diffs(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = prefs::get(cx);
        let d = prefs::get_diff(cx);
        let toggle = |id: &'static str,
                      title: &'static str,
                      about: &'static str,
                      on: bool,
                      set: fn(&mut DiffSettings, bool),
                      first: bool,
                      cx: &mut Context<Self>| {
            setting(
                first,
                title,
                about,
                Switch::new(id)
                    .checked(on)
                    .accessibility_label(title)
                    .on_click(cx.listener(move |this, on: &bool, _, cx| {
                        let mut d = prefs::get_diff(cx);
                        set(&mut d, *on);
                        let save = prefs::save_diff(d, cx);
                        this.report(save, "Diffs", cx);
                        cx.notify();
                    })),
                cx,
            )
        };
        let view = [
            toggle(
                "diff-split",
                "Side by side",
                "Old and new next to each other; off shows one column.",
                d.split,
                |d, v| d.split = v,
                true,
                cx,
            ),
            toggle(
                "diff-wrap",
                "Wrap long lines",
                "Long lines wrap instead of running off the edge.",
                d.wrap,
                |d, v| d.wrap = v,
                false,
                cx,
            ),
            toggle(
                "diff-ws",
                "Ignore whitespace",
                "Hide changes that only touch spaces and tabs.",
                d.ignore_whitespace,
                |d, v| d.ignore_whitespace = v,
                false,
                cx,
            ),
        ];
        let git = [
            setting(
                true,
                "Fetch remote",
                "While a thread is shown, its folder fetches its upstream in the background, as its own account, so \
                 Details can show how far behind it is.",
                self.choice(
                    "threads-fetch",
                    "Fetch remote",
                    &Some(t.fetch_minutes.to_string()),
                    FETCH_CHOICES
                        .iter()
                        .map(|(m, l)| (Some(m.to_string()), (*l).to_owned()))
                        .collect(),
                    |t, v| t.fetch_minutes = v.and_then(|v| v.parse().ok()).unwrap_or(5),
                    cx,
                ),
                cx,
            ),
            setting(
                false,
                "Generate commit messages and PRs",
                "A sparkle button in the Changes tab asks the thread's own account's agent for a commit message or a \
                 pull request title and description. It only fills the field.",
                Switch::new("threads-git-text")
                    .checked(t.generate_git_text)
                    .accessibility_label("Generate commit messages and PRs")
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.set_threads(move |t| t.generate_git_text = on, cx)
                    })),
                cx,
            ),
        ];
        v_flex()
            .gap_8()
            .child(section(
                "Diff view",
                "How a new Changes tab draws a diff. Its header toggles change the same setting.",
                view,
                cx,
            ))
            .child(section(
                "Commits & pull requests",
                "Keeping branches current, and help writing commits.",
                git,
                cx,
            ))
            .into_any_element()
    }

    /// A dropdown of `options` (value, label) setting one app-wide field of the new-thread settings.
    fn choice(
        &self,
        id: &'static str,
        name: &'static str,
        current: &Option<String>,
        options: Vec<(Option<String>, String)>,
        set: fn(&mut ThreadSettings, Option<String>),
        cx: &Context<Self>,
    ) -> AnyElement {
        let label = options
            .iter()
            .find(|(v, _)| v == current)
            .map_or_else(|| current.clone().unwrap_or_default(), |(_, l)| l.clone());
        let pick: super::project_scope::Pick =
            std::rc::Rc::new(move |this, v, cx| this.set_threads(move |t| set(t, v.clone()), cx));
        self.dropdown(id, (name, label), current.clone(), options, pick, cx)
    }
}
