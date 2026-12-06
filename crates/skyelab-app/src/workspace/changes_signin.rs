//! The Changes tab's GitHub sign-in state (#143): whether the folder's own account has a GitHub login, read off the
//! UI thread on each load, and the line that offers Sign in to GitHub when it hasn't.

use super::changes::ChangesView;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::v_flex;
use gpui::{AnyElement, Context, prelude::*};

/// Why Push, Pull and Open PR are inert while signed out.
pub(super) const WHY: &str = "Sign in to GitHub first: this thread's account has no GitHub login";

impl ChangesView {
    /// Reads whether the thread's account (in accounts.toml as saved now) has a GitHub login; never another account's.
    pub(super) fn check_github(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.thread.as_ref().and_then(|t| t.upgrade()) else {
            return;
        };
        let (config, id) = {
            let v = view.read(cx);
            let id = v.thread.as_ref().map(|t| t.account_id.clone());
            (
                v.config.clone(),
                id.or_else(|| v.folder_account.as_ref().map(|a| a.id.clone())),
            )
        };
        let file = cx.try_global::<super::AccountsFile>().map(|f| f.0.clone());
        let dir = self.dir.clone();
        let task = cx.background_spawn(async move {
            let config = super::accounts_now(file.as_deref(), &config);
            let account = config.thread_account(&dir, Some(id.as_deref()?)).ok()?;
            let signed_in = account
                .gh_config_dir
                .as_deref()
                .is_some_and(skyelab_git::gh_logged_in);
            (!signed_in).then(|| account.id.clone())
        });
        self._gh_check = Some(cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.gh_out != out {
                    this.gh_out = out;
                    cx.notify();
                }
            });
        }));
    }

    /// A button that needs the account's GitHub login: inert while signed out, saying why.
    pub(super) fn github_button(&self, id: &'static str, label: String) -> Button {
        let out = self.gh_out.is_some();
        Button::new(id)
            .small()
            .label(label)
            .flex_shrink_0()
            .disabled(self.busy || out)
            .when(out, |b| b.tooltip(WHY))
    }

    /// The sentence and its Sign in button, in place of "Pushes and opens PRs as".
    pub(super) fn render_signed_out(&self, id: String, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        // The note above its button: beside it, a narrow pane wrapped the note to four lines (#238.5).
        v_flex()
            .gap_1p5()
            .items_start()
            .text_size(ui::META)
            .text_color(theme.muted_foreground)
            .child(
                gpui::div()
                    .debug_selector(|| "changes-gh-note".into())
                    .child(skyelab_core::GITHUB_SIGNED_OUT),
            )
            .child(
                Button::new("changes-gh-sign-in")
                    .small()
                    .outline()
                    .icon(ui::SkyeIcon::Github)
                    .label("Sign in to GitHub")
                    .on_click(move |_, window, cx| {
                        let id = id.clone();
                        super::dispatch(Box::new(super::SignInGitHub { id }), window, cx);
                    }),
            )
            .into_any_element()
    }
}
