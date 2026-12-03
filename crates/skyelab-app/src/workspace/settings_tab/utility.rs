use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Utility {
    Usage,
    Scheduled,
}

impl Workspace {
    /// Usage, read from the store again each time it opens (T3's Usage entry).
    pub(in crate::workspace) fn open_usage(
        &mut self,
        _: &OpenUsage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_utility(Utility::Usage, window, cx);
    }

    /// Opens the Scheduled tasks dialog.
    pub(in crate::workspace) fn open_scheduled_tasks(
        &mut self,
        _: &OpenScheduledTasks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_utility(Utility::Scheduled, window, cx);
    }

    pub(in crate::workspace) fn workspace_modal_open(&self) -> bool {
        self.settings_open || self.utility_modal.is_some()
    }

    pub(in crate::workspace) fn utility(&self) -> Option<Utility> {
        self.utility_modal.as_ref().map(|(kind, _)| *kind)
    }

    fn open_utility(&mut self, kind: Utility, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_remote() {
            return;
        }
        self.close_env_menu(window, cx);
        if self.utility() != Some(kind) {
            self.close_settings(window, cx);
            self.utility_modal = Some((kind, window.focused(cx)));
            crate::ui::tooltip::modal_shown(true, window, cx);
        }
        match kind {
            Utility::Usage => {
                self.reload_accounts();
                self.push_config(cx);
                self.refresh_logins(cx);
                let page = self
                    .usage
                    .get_or_insert_with(|| cx.new(usage_page::UsagePage::new))
                    .clone();
                self.reload_usage(cx);
                self.poll_usage(cx);
                page.read(cx).focus_handle(cx).focus(window, cx);
            }
            Utility::Scheduled => {
                let page = self
                    .scheduled
                    .get_or_insert_with(|| {
                        cx.new(|cx| {
                            scheduled::ScheduledPage::new(
                                self.backend.store.clone(),
                                self.accounts_path.clone(),
                                cx,
                            )
                        })
                    })
                    .clone();
                page.update(cx, |page, cx| {
                    page.reload(cx);
                    page.open_pending(window, cx);
                });
                page.read(cx).focus_handle(cx).focus(window, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn utility_focus(&self, cx: &App) -> Option<FocusHandle> {
        match self.utility()? {
            Utility::Usage => self.usage.as_ref().map(|v| v.read(cx).focus_handle(cx)),
            Utility::Scheduled => self.scheduled.as_ref().map(|v| v.read(cx).focus_handle(cx)),
        }
    }

    pub(in crate::workspace) fn close_utility_action(
        &mut self,
        _: &CloseUtility,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.utility_modal.is_some() {
            self.close_settings(window, cx);
        }
    }

    pub(in crate::workspace) fn escape_utility(
        &mut self,
        _: &EscapeUtility,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.utility() {
            Some(Utility::Usage)
                if self
                    .usage
                    .as_ref()
                    .is_some_and(|p| p.read(cx).account.is_some()) =>
            {
                if let Some(page) = &self.usage {
                    page.update(cx, |p, cx| p.set_account(None, cx));
                    page.read(cx).focus_handle(cx).focus(window, cx);
                }
            }
            Some(Utility::Scheduled)
                if self.scheduled.as_ref().is_some_and(|p| {
                    let p = p.read(cx);
                    p.editor.is_some() || p.selected.is_some()
                }) =>
            {
                if let Some(page) = &self.scheduled {
                    page.update(cx, |p, cx| {
                        if p.editor.is_some() {
                            p.leave_editor(window, cx);
                        } else {
                            p.selected = None;
                            cx.notify();
                        }
                    });
                    page.read(cx).focus_handle(cx).focus(window, cx);
                }
            }
            Some(_) => self.close_settings(window, cx),
            None => {}
        }
        cx.stop_propagation();
    }
}
