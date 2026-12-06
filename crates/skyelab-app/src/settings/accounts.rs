//! Settings → Providers' account actions: saving the form (Edit in the detail pane, and the add dialog), removing,
//! the folder picker, and the edit form itself. The page lives in `providers`.

use super::*;
use crate::ui;
use crate::ui::SkyeIcon;
use crate::ui::TextField;
use crate::ui::{h_flex, v_flex};
use gpui::{AnyElement, px};

/// An id made from a name: lowercase letters, digits and dashes ("Acme Team" → `acme-team`).
pub(super) fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// The provider's logo in its official colors on a neutral 32 px tile, with the account's color as a dot on the
/// tile's corner: the color is never put on the logo (docs/design/third-party-marks.md).
pub(crate) fn provider_mark(provider: Provider, color: gpui::Hsla, cx: &gpui::App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .relative()
        .flex_shrink_0()
        .size_8()
        .flex()
        .items_center()
        .justify_center()
        .rounded(ui::RADIUS)
        .bg(theme.secondary)
        .border_1()
        .border_color(theme.border)
        .child(ui::provider_logo(provider, px(16.), cx))
        .child(
            div()
                .absolute()
                .right(px(-2.))
                .bottom(px(-2.))
                .size(px(10.))
                .rounded_full()
                .bg(color)
                .border_2()
                .border_color(theme.background),
        )
}

impl Settings {
    pub(crate) fn save_account(
        &mut self,
        _: &SaveAccount,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = |input: &Entity<TextInput>| input.read(cx).value().trim().to_string();
        let label = value(&self.label_input);
        let typed_id = value(&self.id_input);
        let id = self.editing.clone().unwrap_or_else(|| {
            if typed_id.is_empty() {
                slug(&label)
            } else {
                typed_id
            }
        });
        let typed_dir = value(&self.dir_input);
        let config_dir = match dirs::home_dir() {
            Some(home) if typed_dir.is_empty() && self.editing.is_none() => {
                skyelab_core::onboarding::default_config_dir(&home, self.provider, &id)
                    .unwrap_or_default()
            }
            _ => PathBuf::from(typed_dir),
        };
        let account = Account {
            id,
            label,
            config_dir,
            provider: self.provider,
            gh_config_dir: Some(value(&self.gh_input))
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
            ssh_agent: false,
        };
        let adding = self.editing.is_none();
        let saved = self.apply(
            |c| {
                if adding {
                    c.add_account(account)
                } else {
                    // Not in the form (accounts.toml only): an edit keeps what the file says now.
                    let ssh_agent = c
                        .accounts
                        .iter()
                        .find(|a| a.id == account.id)
                        .is_some_and(|a| a.ssh_agent);
                    c.update_account(Account {
                        ssh_agent,
                        ..account
                    })
                }
            },
            window,
            cx,
        );
        if saved {
            self.reset_form(window, cx);
        }
    }

    /// Cmd-Enter saves only an open edit: the add dialog saves through its own buttons, and its inputs may still hold
    /// a cancelled account's values.
    pub(in crate::settings) fn save_shortcut(
        &mut self,
        _: &SaveAccount,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.is_some() {
            self.save_account(&SaveAccount, window, cx);
        }
    }

    /// Esc: closes an open edit; with none, it closes the modal. (The add dialog takes its own Esc.)
    pub(super) fn cancel_edit(
        &mut self,
        _: &CancelEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.section != Section::Accounts || self.editing.is_none() {
            return cx.emit(SettingsEvent::Closed);
        }
        self.reset_form(window, cx);
    }

    /// Closes an edit and empties the form.
    pub(in crate::settings) fn reset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The form's field may hold the focus: leaving it on nothing would close Settings (its focus-out).
        let row = self
            .editing
            .take()
            .and_then(|id| self.providers.rows.get(&id).cloned())
            .filter(|_| self.focus.contains_focused(window, cx));
        if let Some(row) = row {
            window.focus(&row, cx);
        }
        self.provider = Provider::Claude;
        for input in [
            &self.id_input,
            &self.label_input,
            &self.dir_input,
            &self.gh_input,
        ] {
            input.update(cx, |s, cx| s.set_value("", window, cx));
        }
        cx.notify();
    }

    pub(super) fn edit_account(
        &mut self,
        action: &EditAccount,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self
            .config
            .accounts
            .iter()
            .find(|a| a.id == action.id)
            .cloned()
        else {
            return;
        };
        self.providers.selected = Some(account.id.clone());
        self.editing = Some(account.id.clone());
        self.provider = account.provider;
        let dir = account.config_dir.display().to_string();
        let gh = account
            .gh_config_dir
            .as_ref()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        for (input, text) in [
            (&self.id_input, account.id.clone()),
            (&self.label_input, account.label.clone()),
            (&self.dir_input, dir),
            (&self.gh_input, gh),
        ] {
            input.update(cx, |s, cx| s.set_value(text, window, cx));
        }
        self.label_input.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    pub(super) fn remove_account(
        &mut self,
        a: &RemoveAccount,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.config.accounts.iter().position(|x| x.id == a.id);
        let shown = self.selected_account_id().as_deref() == Some(a.id.as_str());
        if self.apply(|c| c.remove_account(&a.id), window, cx)
            && shown
            && let Some(at) = at
        {
            self.select_after_remove(at);
        }
    }

    /// Opens the folder picker for the form's config folder field.
    pub(in crate::settings) fn pick_config_dir(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use folder".into()),
        });
        self._pick = Some(cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.pop() else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                let text = path.display().to_string();
                this.dir_input
                    .update(cx, |s, cx| s.set_value(text, window, cx));
            });
        }));
    }

    /// An account's edit form in the detail pane: name, config folder, GitHub folder.
    pub(in crate::settings) fn render_form(
        &self,
        editing: Option<&Account>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let muted = cx.theme().muted_foreground;
        let field = |title: &str, hint: &str, input: AnyElement| {
            v_flex()
                .gap_1p5()
                .child(
                    h_flex()
                        .gap_2()
                        .text_size(ui::META)
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .child(title.to_owned()),
                        )
                        .child(div().text_color(muted).child(hint.to_owned())),
                )
                .child(input)
        };
        let title = match editing {
            Some(a) => format!("Edit {}", a.label),
            None => "Add account".into(),
        };
        let theme = cx.theme();
        v_flex()
            .id("account-form")
            .debug_selector(|| "account-form".into())
            .gap_4()
            .p_4()
            .rounded(ui::RADIUS_LG)
            .border_1()
            .border_color(theme.ring.opacity(0.5))
            .bg(theme.background)
            .child(
                div()
                    .text_size(ui::BODY)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        div().flex_1().child(field(
                            "Name",
                            "e.g. Work, Personal",
                            TextField::new(&self.label_input)
                                .accessibility_label("Account name")
                                .into_any_element(),
                        )),
                    )
                    .when(editing.is_none(), |d| {
                        d.child(
                            div().w(gpui::px(180.)).child(field(
                                "Id",
                                "optional",
                                TextField::new(&self.id_input)
                                    .accessibility_label("Account id")
                                    .into_any_element(),
                            )),
                        )
                    }),
            )
            .child(field(
                "Config folder",
                "where this login lives",
                h_flex()
                    .gap_2()
                    .child(
                        div().flex_1().min_w_0().child(
                            TextField::new(&self.dir_input)
                                .accessibility_label("Account config folder"),
                        ),
                    )
                    .child(
                        Button::new("pick-config-dir")
                            .outline()
                            .icon(SkyeIcon::FolderOpen)
                            .label("Choose…")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.pick_config_dir(window, cx)),
                            ),
                    )
                    .into_any_element(),
            ))
            .child(field(
                "GitHub folder",
                "optional: its own gh login for push and pull requests",
                TextField::new(&self.gh_input)
                    .accessibility_label("GitHub config folder")
                    .into_any_element(),
            ))
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .when(editing.is_some() || !self.config.accounts.is_empty(), |d| {
                        d.child(Button::new("cancel-edit").label("Cancel").ghost().on_click(
                            cx.listener(|this, _, window, cx| {
                                this.cancel_edit(&CancelEdit, window, cx)
                            }),
                        ))
                    })
                    .child(
                        Button::new("save-account")
                            .label(if editing.is_some() {
                                "Save"
                            } else {
                                "Add account"
                            })
                            .primary()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_account(&SaveAccount, window, cx)
                            })),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn slug_makes_an_id_from_a_name() {
        assert_eq!(super::slug("Acme Team (Work)"), "acme-team-work");
        assert_eq!(super::slug("  Personal  "), "personal");
        assert_eq!(super::slug("!!"), "");
    }
}
