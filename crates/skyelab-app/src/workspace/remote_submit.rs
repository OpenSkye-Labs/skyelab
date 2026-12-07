//! A remote client's text, sent through a thread view as cmd-enter sends it.

use super::ThreadView;
use gpui::{Context, Window};

impl ThreadView {
    /// A prompt sent again from the timeline (Send again, Retry); a refusal shows why.
    pub(in crate::workspace) fn send_again(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(why) = self.submit_remote(text, window, cx) {
            self.show_error(anyhow::anyhow!(why), cx);
        }
    }

    /// A remote client's prompt or follow-up, sent exactly as cmd-enter sends it. The user's draft is kept.
    /// `Err` says why it was refused (no default here, ended thread, account turned off).
    pub(in crate::workspace) fn submit_remote(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        // Another machine's files may go alone (`submit_remote_with`), as a local send's may.
        if text.trim().is_empty() && self.composer.external_attachments.is_empty() {
            return Err("the prompt is empty".into());
        }
        // Another machine can't pile up messages (and their files) behind a running turn.
        if self.composer.queue.iter().count() >= crate::remote::MAX_OUTSIDE_QUEUED {
            return Err(
                "too many messages are waiting in this thread; try again after its turn".into(),
            );
        }
        // Refused here with the reason, before the composer takes a text that may be megabytes long.
        if let Some(why) = skyelab_core::prompt::over_limit(text) {
            return Err(why);
        }
        // shortcut: another machine's new thread runs under this folder's default only; upgrade when a remote turn carries its own account.
        if self.thread.is_none()
            && self.required_account.is_none()
            && self.config.default_for(&self.cwd).is_none()
        {
            return Err(
                "this folder isn't bound to an account on this machine; bind it there first".into(),
            );
        }
        if let Some(why) = self
            .thread
            .as_ref()
            .and_then(crate::workspace::thread::history_refusal)
        {
            return Err(for_remote(why));
        }
        let draft = self.prompt.read(cx).value().to_string();
        // Cleared so a refusal that sets the same message again (an account turned off) still shows up as new.
        let error = self.error.take();
        let refused = self.resume_refused.take();
        self.prompt
            .update(cx, |p, cx| p.set_value(text, window, cx));
        self.submit_external(window, cx);
        // It clears the prompt exactly when it took the text; files alone, when it took the files.
        let taken = match text.trim().is_empty() {
            true => self.composer.external_attachments.is_empty(),
            false => self.prompt.read(cx).value().is_empty(),
        };
        self.set_prompt(draft, window, cx);
        if taken {
            return Ok(());
        }
        // A stopped thread's resume was refused: the thread's account may no longer run in its folder.
        if let Some(why) = &self.resume_refused {
            self.error = error;
            return Err(for_remote(why.to_string()));
        }
        self.resume_refused = refused;
        let rebound = self.error.is_some(); // the only refusal send_prompt explains in `error`
        if !rebound {
            self.error = error;
        }
        Err(if self.needs_binding {
            "this folder isn't bound to an account on this machine; bind it there first"
        } else if rebound {
            "this thread's account can't run in this folder now; start a new thread"
        } else if self.read_only {
            "this thread has ended"
        } else {
            "this thread is still starting; try again"
        }
        .into())
    }
}

/// A refusal as another machine may read it: one naming an account by an email-shaped label or id, or a local path,
/// says so in general words instead (nothing with an '@' or a path leaves this machine); the details stay in this
/// machine's tab.
fn for_remote(why: String) -> String {
    match why.contains(['@', '/', '\\']) {
        true => {
            "this thread can't continue here: its folder or account changed on this machine".into()
        }
        false => why,
    }
}

#[cfg(test)]
mod tests {
    use super::for_remote;

    #[test]
    fn a_refusal_with_an_email_or_a_path_never_leaves_this_machine() {
        for why in [
            "account 'me@example.com' is turned off for this project",
            "/Users/me/work no longer resolves to the folder you confirmed",
            r"C:\work no longer resolves to the folder you confirmed",
        ] {
            let out = for_remote(why.into());
            assert!(!out.contains(['@', '/', '\\']), "{out}");
        }
        let plain = "account 'work' is turned off for this project; nothing was started";
        assert_eq!(for_remote(plain.into()), plain);
    }
}
