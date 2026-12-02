//! Settings → Folder bindings: folder bindings as folder → account rows, a stale binding explained in one
//! sentence with Re-confirm, and a field that tells which account a folder runs on.

use super::widgets::{path_line, path_text, section};
use super::*;
use crate::ui;
use crate::ui::PopupMenuItem;
use crate::ui::SkyeIcon;
use crate::ui::TextField;
use crate::ui::{Icon, h_flex, v_flex};

#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct RemoveBinding {
    pub path: PathBuf,
}

#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct ReconfirmBinding {
    pub path: PathBuf,
    /// The folder the row showed; core refuses if the path resolves elsewhere by the click.
    pub now: PathBuf,
}

/// Test a folder's Bind to…: binds the tested `path` to `account`, refused unless it still leads to `real`.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct BindTested {
    pub path: PathBuf,
    pub real: PathBuf,
    pub account: String,
}

/// Why a stale binding stops agents, in one sentence.
fn stale_reason(confirmed: bool, resolves: bool) -> &'static str {
    match (confirmed, resolves) {
        (_, false) => {
            "This folder can't be found now (moved, or a broken link). Agents won't start here until you fix or remove it."
        }
        (false, true) => {
            "An older SkyeLab bound this folder without confirming it. Re-confirm to let agents start here."
        }
        (true, true) => {
            "This path now leads to a different folder than the one you confirmed. Re-confirm if that's intended."
        }
    }
}

impl Settings {
    pub(super) fn bind_folder(
        &mut self,
        _: &BindFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.binding_account.clone() else {
            self.error = Some("pick an account first, then choose the folder".into());
            cx.notify();
            return;
        };
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Bind".into()),
        });
        self._pick = Some(cx.spawn_in(window, async move |this, cx| {
            let path = match picked.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => Ok(paths.swap_remove(0)),
                Ok(Ok(_)) | Err(_) => return, // cancelled, or the dialog went away
                Ok(Err(e)) => Err(e),
            };
            // The view may be gone by now; nothing to do then.
            let _ = this.update_in(cx, |this, window, cx| match path {
                Ok(path) => {
                    this.apply(
                        |c| c.add_binding(Binding::new(path, account.to_string())),
                        window,
                        cx,
                    );
                }
                Err(e) => {
                    this.error = Some(format!("folder picker failed: {e:#}"));
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn bind_tested(
        &mut self,
        a: &BindTested,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The core keeps a missing tail, so a typo or a file would bind: only the existing folder that was tested.
        let now = std::fs::canonicalize(&a.path)
            .ok()
            .filter(|_| a.path.is_dir());
        if now.as_ref() != Some(&a.real) {
            self.error = Some(format!(
                "{} isn't the folder you tested any more; test it again",
                a.path.display()
            ));
            return cx.notify();
        }
        let (path, account) = (a.path.clone(), a.account.clone());
        self.apply(|c| c.add_binding(Binding::new(path, account)), window, cx);
    }

    pub(super) fn reconfirm_binding(
        &mut self,
        a: &ReconfirmBinding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply(|c| c.reconfirm_binding(&a.path, &a.now), window, cx);
    }

    pub(super) fn render_projects(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        v_flex()
            .gap_8()
            .child(self.render_bindings(cx))
            .child(self.render_test(cx))
            .child(self.render_import(cx))
            .into_any_element()
    }

    /// Import from T3 Code: opens the preview, where nothing is bound until confirmed.
    fn render_import(&self, cx: &mut Context<Self>) -> impl IntoElement {
        section(
            "Import",
            "Bring in projects and threads from other apps.",
            [super::widgets::setting(
                true,
                "Import from T3 Code",
                "Shows T3 Code's projects with a suggested account each; you confirm before anything is bound.",
                ui::Button::new("settings-import-t3")
                    .small()
                    .label("Review…")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::ImportT3))),
                cx,
            )],
            cx,
        )
    }

    fn render_bindings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let badge_of = |id: &str| match self.config.accounts.iter().find(|a| a.id == id) {
            Some(a) => ui::AccountBadge::of(a).chip(),
            None => ui::AccountBadge::new(id.to_string(), id.to_string()).chip(),
        };
        let rows: Vec<_> = self
            .config
            .bindings
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let theme = cx.theme();
                let remove = RemoveBinding {
                    path: b.path.clone(),
                };
                let stale = self.stale.iter().find(|(p, _)| *p == b.path);
                let now = stale.and_then(|(_, now)| now.clone());
                let reconfirm = now.clone().map(|now| ReconfirmBinding {
                    path: b.path.clone(),
                    now,
                });
                let id = b.path.display().to_string();
                let name = b
                    .path
                    .file_name()
                    .map_or_else(|| id.clone(), |n| n.to_string_lossy().into_owned());
                let warn = ui::ink(theme, theme.warning);
                let reconfirm = reconfirm.map(|reconfirm| {
                    Button::new(SharedString::from(format!("reconfirm-{id}")))
                        .label("Re-confirm")
                        .xsmall()
                        .warning()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.reconfirm_binding(&reconfirm, window, cx)
                        }))
                });
                let theme = cx.theme();
                let notes: Vec<_> = self
                    .notes
                    .iter()
                    .filter(|(p, _)| *p == b.path)
                    .map(|(_, n)| {
                        div()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(super::binding_undo::note_text(n))
                    })
                    .collect();
                let details = stale.map(|_| {
                    v_flex()
                        .items_start()
                        .gap_1()
                        .pt_1()
                        .child(
                            div()
                                .text_size(ui::META)
                                .text_color(warn)
                                .child(stale_reason(b.resolved().is_some(), now.is_some())),
                        )
                        .children(now.as_deref().filter(|n| *n != b.path).map(|n| {
                            h_flex()
                                .gap_1()
                                .text_size(ui::META)
                                .text_color(theme.muted_foreground)
                                .child(div().flex_shrink_0().child("Now leads to"))
                                .child(path_text(format!("now-{id}"), n))
                        }))
                        .children(reconfirm)
                });
                super::widgets::row(i == 0, cx)
                    .items_start()
                    .gap_3()
                    .child(
                        div().pt_0p5().child(
                            Icon::new(SkyeIcon::Folder)
                                .size_4()
                                .text_color(theme.muted_foreground),
                        ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            // Room for a short path ("~/work") before the account column gives way.
                            .min_w(gpui::px(120.))
                            .gap_0p5()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .child(name),
                                    )
                                    .when(stale.is_some(), |d| {
                                        d.child(
                                            ui::Pill::new("Stale")
                                                .color(ui::Status::Stale.color(theme)),
                                        )
                                    }),
                            )
                            .child(path_line(format!("path-{id}"), &b.path, cx))
                            .children(notes)
                            .children(details),
                    )
                    .child(
                        // A fixed column, so every row's arrow and account line up.
                        // It gives way on a narrow dialog before the folder's path does.
                        h_flex()
                            .w(gpui::px(200.))
                            .min_w(gpui::px(120.))
                            .gap_2()
                            .child(
                                Icon::new(SkyeIcon::ArrowRight)
                                    .size_3p5()
                                    .text_color(theme.muted_foreground),
                            )
                            .child(div().max_w_48().child(badge_of(&b.account))),
                    )
                    .child(
                        // Centred on the name and account line (20 px) rather than 4 px under it.
                        div().mt(gpui::px(-4.)).child(
                            Button::new(SharedString::from(format!("unbind-{id}")))
                                .icon(SkyeIcon::Unlink)
                                .tooltip("Remove binding")
                                .accessibility_label(format!(
                                    "Remove binding: {}",
                                    b.path.display()
                                ))
                                .small()
                                .ghost()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.remove_binding(&remove, window, cx)
                                })),
                        ),
                    )
                    .into_any_element()
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            super::widgets::row(true, cx)
                .justify_center()
                .py_8()
                .child(ui::EmptyState::new("No folders bound yet").hint(
                    "Agents won't start anywhere until you bind one. Pick an account below, then a folder.",
                ))
                .into_any_element()
        });
        let choices = self.binding_choices(cx);
        let picked = self.binding_account.clone();
        let account_label = picked
            .as_ref()
            .and_then(|id| choices.iter().find(|c| &c.id == id))
            .map(|c| c.label.clone())
            .unwrap_or_else(|| SharedString::from("Pick an account"));
        let view = cx.entity().downgrade();
        let theme = cx.theme();
        let add = h_flex()
            .px_4()
            .py_3()
            .gap_2()
            .border_t_1()
            .border_color(theme.border)
            // The caption wraps before the picker gives way: the picker cut to "…" named nothing (#211).
            .child(
                div()
                    .min_w_0()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child("Bind a folder to"),
            )
            .child(
                div().flex_shrink_0().max_w(gpui::px(240.)).child(
                    Button::new("binding-account")
                        .outline()
                        .small()
                        .accessibility_label(format!("Account for new binding: {account_label}"))
                        .label(account_label)
                        .tooltip("Account for new binding")
                        .disabled(choices.is_empty())
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _, _| {
                            for AccountChoice { label, id } in choices.clone() {
                                let view = view.clone();
                                let on = picked.as_ref() == Some(&id);
                                menu = menu.item(PopupMenuItem::new(label).checked(on).on_click(
                                    move |_, _, cx| {
                                        let id = id.clone();
                                        let _ = view.update(cx, |this, cx| {
                                            this.binding_account = Some(id);
                                            cx.notify();
                                        });
                                    },
                                ));
                            }
                            menu
                        }),
                ),
            )
            .child(div().flex_1())
            .child(
                Button::new("bind-folder")
                    .label("Choose folder…")
                    .icon(SkyeIcon::FolderOpen)
                    .small()
                    .primary()
                    .disabled(self.binding_account.is_none())
                    .on_click(
                        cx.listener(|this, _, window, cx| {
                            this.bind_folder(&BindFolder, window, cx)
                        }),
                    ),
            )
            .into_any_element();
        section(
            "Folder bindings",
            "Every folder under a binding runs on that account. The deepest binding wins; nothing falls back to a default.",
            rows.into_iter().chain(empty).chain(std::iter::once(add)),
            cx,
        )
    }

    /// Bind to…: the tested path, bound in place to the account picked here (#31).
    fn render_bind_tested(
        &self,
        path: PathBuf,
        real: PathBuf,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let choices = self.binding_choices(cx);
        let view = cx.entity().downgrade();
        Button::new("bind-tested")
            .outline()
            .xsmall()
            .label("Bind to…")
            .accessibility_label("Bind this folder to an account")
            .tooltip(format!("Bind {} to an account", path.display()))
            .disabled(choices.is_empty())
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for AccountChoice { label, id } in choices.clone() {
                    let (view, path, real) = (view.clone(), path.clone(), real.clone());
                    menu = menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                        let bind = BindTested {
                            path: path.clone(),
                            real: real.clone(),
                            account: id.to_string(),
                        };
                        let _ = view.update(cx, |this, cx| this.bind_tested(&bind, window, cx));
                    }));
                }
                menu
            })
    }

    fn render_test(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let result = match &self.test_result {
            None => None,
            Some(Some(a)) => Some(
                h_flex()
                    .gap_2()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child("Runs as")
                    .child(ui::AccountBadge::of(a).chip()),
            ),
            Some(None) => Some(
                h_flex()
                    .gap_2()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(ui::AccountBadge::unbound().chip())
                    .child("Agents won't start here until you bind it")
                    .children(
                        self.test_path
                            .clone()
                            .zip(self.test_real.clone())
                            .map(|(path, real)| self.render_bind_tested(path, real, cx)),
                    ),
            ),
        };
        section(
            "Test a folder",
            "Type a path to see which account its agents would run on.",
            [super::widgets::row(true, cx)
                .flex_col()
                .items_start()
                .gap_2()
                .child(div().w_full().child(
                    TextField::new(&self.test_input).accessibility_label("Folder path to test"),
                ))
                .children(result)
                .into_any_element()],
            cx,
        )
    }
}

impl Settings {
    /// The account menus' entries: `account_ids`, with an account whose sign-in check said "signed out" marked, so
    /// nobody binds a folder to an account that can't run anything without seeing it.
    pub(super) fn binding_choices(&self, cx: &App) -> Vec<AccountChoice> {
        let login = self.login.read(cx);
        let signed_out = |id: &str| {
            self.config
                .accounts
                .iter()
                .find(|a| a.id == id)
                .is_some_and(|a| crate::workspace::login_status::Status::signed_out(login.get(a)))
        };
        account_ids(&self.config)
            .into_iter()
            .map(|mut c| {
                if signed_out(&c.id) {
                    c.label = format!("{} · Not signed in", c.label).into();
                }
                c
            })
            .collect()
    }
}
