//! What the user sees of apps outside SkyeLab: the approval dialog a waiting client's first connection raises, the
//! Connect dialog that makes a client and shows its config, and the actions behind their buttons (and Settings →
//! Connected apps), so SKYELAB_VERIFY_ACTIONS can drive them.

use super::Workspace;
use super::outside_mcp::{OutsideLive, OutsidePrompt};
use crate::ui::{self, ActiveTheme as _, Button, SegmentedControl, TestSupportExt as _};
use gpui::{Action, App, Context, Global, SharedString, Window, div, prelude::*};
use skyelab_core::outside_clients::{self as clients, Kind};
use std::time::Duration;

/// Allow can't be pressed until this long after the dialog shows, so a keystroke meant elsewhere can't approve.
pub(crate) const ARM: Duration = Duration::from_secs(1);

#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct AllowOutsideApp {
    pub id: String,
}

/// Deny (a waiting app) and Revoke (an allowed one) both delete the client.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct RevokeOutsideApp {
    pub id: String,
}

#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct ConnectOutsideApp {
    pub kind: Kind,
    pub account: String,
}

/// The palette's "Use in another app": Settings → Connected apps, with the Connect dialog open.
#[derive(Clone, PartialEq, Default, Action)]
#[action(namespace = skyelab)]
pub struct UseInAnotherApp;

/// Why the last Connected apps action failed, if it did.
#[derive(Default)]
pub(crate) struct OutsideError(pub Option<String>);

impl Global for OutsideError {}

/// The client the Connect dialog just made: its id and kind, so the dialog shows its config.
#[derive(Default)]
pub(crate) struct JustConnected(pub Option<(String, Kind)>);

impl Global for JustConnected {}

/// The window whose Connect dialog is open: the approval prompt for the client it just made takes its place instead of
/// stacking on it (#124).
#[derive(Default)]
pub(crate) struct ConnectOpen(pub Option<gpui::AnyWindowHandle>);

impl Global for ConnectOpen {}

/// The account's label among `accounts`, as the rest of the app names it; its id when it's no longer configured.
pub(crate) fn account_label(id: &str, accounts: &[skyelab_core::Account]) -> String {
    accounts
        .iter()
        .find(|a| a.id == id)
        .map_or_else(|| id.to_owned(), |a| a.label.clone())
}

fn dispatch(
    action: Box<dyn Action>,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| crate::workspace::dispatch(action.boxed_clone(), window, cx)
}

impl Workspace {
    pub(super) fn allow_outside_app(
        &mut self,
        a: &AllowOutsideApp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let failed = self.approve_outside_app(&a.id, cx).err();
        self.outside_result(failed, cx);
        ui::close_dialog(window, cx);
    }

    pub(super) fn revoke_outside_action(
        &mut self,
        a: &RevokeOutsideApp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asked = self
            .outside_approval_prompt(cx)
            .is_some_and(|(id, _)| id == a.id);
        let failed = self.revoke_outside_app(&a.id, cx).err();
        self.outside_result(failed, cx);
        if asked {
            ui::close_dialog(window, cx);
        }
    }

    pub(super) fn connect_outside_action(
        &mut self,
        a: &ConnectOutsideApp,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.connect_outside_app(a.kind.label(), a.kind, &a.account, cx) {
            Ok(id) => cx.set_global(JustConnected(Some((id, a.kind)))),
            Err(e) => self.outside_result(Some(e), cx),
        }
        cx.notify();
    }

    pub(super) fn use_in_another_app(
        &mut self,
        _: &UseInAnotherApp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings_at(crate::settings::Section::ConnectedApps, window, cx);
        open_connect(window, cx);
    }

    /// What the last Connected apps action said, shown on that page.
    fn outside_result(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        cx.set_global(OutsideError(error));
        cx.notify();
    }

    /// Opens the approval dialog for the client a hello just asked about.
    pub(super) fn show_outside_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asking) = cx
            .try_global::<OutsidePrompt>()
            .and_then(|p| p.asking.clone())
        else {
            return;
        };
        let id = asking.id.clone();
        let account = account_label(&asking.account, &configured_accounts(cx));
        // One dialog at a time: the Connect dialog that made this app steps aside for its approval, in its own window
        // (the prompt opens in the hub window). Another client's call leaves it alone.
        let made_here = cx
            .try_global::<JustConnected>()
            .and_then(|j| j.0.as_ref())
            .is_some_and(|(made, _)| *made == id);
        if let Some(connect) = cx
            .try_global::<ConnectOpen>()
            .and_then(|c| c.0)
            .filter(|_| made_here)
        {
            cx.set_global(ConnectOpen(None));
            if connect == window.window_handle() {
                ui::close_dialog(window, cx);
            } else {
                let _ = connect.update(cx, |_, window, cx| ui::close_dialog(window, cx));
            }
        }
        let rearm = window.window_handle();
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(ARM).await;
            let _ = rearm.update(cx, |_, window, _| window.refresh());
        })
        .detach();
        ui::open_dialog(window, cx, move |dialog, _, cx| {
            let muted = cx.theme().muted_foreground;
            let armed = asking.shown_at.elapsed() >= ARM;
            let reported = if asking.reported.is_empty() {
                "It didn't say what it is.".to_owned()
            } else {
                format!(
                    "It says it is: {} (as the app reports it).",
                    asking.reported
                )
            };
            dialog
                .w(gpui::px(460.))
                .title(format!("Allow {} to use SkyeLab?", asking.name))
                .on_close({
                    let id = id.clone();
                    move |_, _, cx| close_prompt(&id, cx)
                })
                .child(
                    ui::v_flex()
                        .gap_3()
                        .child({
                            let text = format!(
                                "{} wants to start and drive threads in projects bound to {account}, from outside \
                                 SkyeLab. It reaches only the threads it starts.",
                                asking.name
                            );
                            div()
                                .id("outside-ask-text")
                                .test_support()
                                .role(gpui::accesskit::Role::Label)
                                .aria_label(text.clone())
                                .child(text)
                        })
                        .child(div().text_color(muted).child(reported))
                        .child(div().text_color(muted).child("Only allow an app you just connected yourself.")),
                )
                .footer(
                    ui::dialog_footer()
                        .child(
                            Button::new("outside-deny")
                                .outline()
                                .small()
                                .label("Deny")
                                .on_click(dispatch(Box::new(RevokeOutsideApp { id: id.clone() }))),
                        )
                        .child(
                            Button::new("outside-allow")
                                .primary()
                                .small()
                                .label("Allow")
                                .disabled(!armed)
                                .tab_stop(armed)
                                .on_click(dispatch(Box::new(AllowOutsideApp { id: id.clone() }))),
                        ),
                )
        });
    }
}

/// The dialog closed (Esc, ✕, the backdrop): the client stays waiting and isn't asked about again this run.
fn close_prompt(id: &str, cx: &mut App) {
    let prompt = cx.default_global::<OutsidePrompt>();
    if prompt.asking.as_ref().is_some_and(|a| a.id == id) {
        prompt.asking = None;
    }
    prompt.dismissed.insert(id.to_owned());
}

/// The Connect dialog: pick the app and its one account, then copy the config it shows. Each row has a label, the
/// account row lists only the accounts the chosen app runs on, and a signed-out one says so (#72).
pub(crate) fn open_connect(window: &mut Window, cx: &mut App) {
    cx.set_global(JustConnected(None));
    cx.set_global(ConnectOpen(Some(window.window_handle())));
    // No account is picked for the user: the one an app may use is their choice. Kept by id, so a list filtered by
    // another app can't move the pick onto a different account.
    let picked = std::rc::Rc::new(std::cell::RefCell::new((0usize, None::<String>)));
    ui::open_dialog(window, cx, move |dialog, _, cx| {
        let all = configured_accounts(cx);
        let (kind_ix, account) = picked.borrow().clone();
        let kind = Kind::ALL[kind_ix];
        let login = crate::workspace::login_status::LoginStatus::shared(cx);
        let login = login.read(cx);
        let accounts: Vec<(String, String)> = all
            .iter()
            .filter(|a| kind.accepts(a.provider))
            .map(|a| {
                let signed_out = crate::workspace::login_status::Status::signed_out(login.get(a));
                let label = if signed_out {
                    format!("{} · Not signed in", a.label)
                } else {
                    a.label.clone()
                };
                (a.id.clone(), label)
            })
            .collect();
        let account_ix = account
            .as_ref()
            .and_then(|id| accounts.iter().position(|(a, _)| a == id));
        let muted = cx.theme().muted_foreground;
        let made = cx.try_global::<JustConnected>().and_then(|j| j.0.clone());
        let field = |id: &'static str, text: &'static str| {
            div()
                .debug_selector(move || id.into())
                .text_size(ui::META)
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(muted)
                .child(text)
        };
        let body = match &made {
            Some((id, kind)) => snippet_body(id, *kind, &all, cx),
            None if all.is_empty() => ui::v_flex()
                .child(
                    div()
                        .text_color(muted)
                        .child("Add an account in Settings → Accounts first."),
                )
                .into_any_element(),
            None => {
                let (set_kind, set_account) = (picked.clone(), picked.clone());
                let account_row = if accounts.is_empty() {
                    div()
                        .text_color(muted)
                        .child(format!(
                            "No account runs {}. Add one in Settings → Accounts.",
                            kind.label()
                        ))
                        .into_any_element()
                } else {
                    let ids: Vec<String> = accounts.iter().map(|(id, _)| id.clone()).collect();
                    SegmentedControl::new("outside-account")
                        .accessibility_label("Account")
                        // Account names are long: they wrap in the dialog instead of running past it (#124).
                        .wrap()
                        .items(accounts.iter().map(|(_, label)| label.clone()))
                        .selected(account_ix)
                        .on_click(move |ix, window, _| {
                            set_account.borrow_mut().1 = ids.get(*ix).cloned();
                            window.refresh();
                        })
                        .into_any_element()
                };
                ui::v_flex()
                    .gap_3()
                    .child("Which app, and the one account it may use. It reaches only projects bound to that account.")
                    .child(
                        ui::v_flex()
                            .gap_1p5()
                            .child(field("outside-kind-label", "App"))
                            .child(
                                SegmentedControl::new("outside-kind")
                                    .accessibility_label("App")
                                    .items(Kind::ALL.iter().map(|k| k.label()))
                                    .selected(Some(kind_ix))
                                    .on_click(move |ix, window, _| {
                                        // Another app runs on other accounts: the pick starts over.
                                        *set_kind.borrow_mut() = (*ix, None);
                                        window.refresh();
                                    }),
                            ),
                    )
                    .child(
                        ui::v_flex()
                            .gap_1p5()
                            .child(field("outside-account-label", "Account"))
                            .child(account_row),
                    )
                    .into_any_element()
            }
        };
        let chosen = account_ix.map(|ix| accounts[ix].0.clone());
        let footer = match &made {
            None if !all.is_empty() => ui::dialog_footer()
                .child(ui::dialog_cancel("outside-connect-cancel"))
                .child(
                    Button::new("outside-connect-create")
                        .primary()
                        .small()
                        .label("Connect")
                        .disabled(chosen.is_none())
                        .on_click(dispatch(Box::new(ConnectOutsideApp {
                            kind,
                            account: chosen.unwrap_or_default(),
                        }))),
                ),
            _ => ui::dialog_footer().child(
                Button::new("outside-connect-done")
                    .primary()
                    .small()
                    .label("Done")
                    .on_click(|_, window, cx| ui::close_dialog(window, cx)),
            ),
        };
        dialog
            .w(gpui::px(560.))
            .title("Use SkyeLab in another app")
            .on_close(|_, _, cx| cx.set_global(ConnectOpen(None)))
            .child(body)
            .footer(footer)
    });
}

fn configured_accounts(cx: &App) -> Vec<skyelab_core::Account> {
    cx.try_global::<crate::workspace::AccountsFile>()
        .and_then(|f| skyelab_core::AccountsConfig::load(&f.0).ok())
        .map(|c| c.accounts)
        .unwrap_or_default()
}

fn snippet_body(
    id: &str,
    kind: Kind,
    accounts: &[skyelab_core::Account],
    cx: &App,
) -> gpui::AnyElement {
    let theme = cx.theme();
    let account = cx
        .try_global::<OutsideLive>()
        .and_then(|l| {
            super::outside_mcp::lock_clients(&l.clients)
                .find(id)
                .map(|c| c.account.clone())
        })
        .unwrap_or_default();
    let bin = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "skyelab".into());
    let server = clients::server_name(&account);
    let text: SharedString = match kind {
        Kind::Cli => clients::cli_snippet(&bin, &account),
        _ => clients::snippet(kind, &server, &bin, id),
    }
    .into();
    let how = match kind {
        Kind::ClaudeCode => "Run this in a terminal, then start Claude Code:",
        Kind::Codex => "Run this in a terminal, then start Codex:",
        Kind::Other => "Add this MCP server to the app's config:",
        Kind::Cli => {
            "Run this in a terminal to connect; then use skyelab thread start, send, show and wait:"
        }
    };
    ui::v_flex()
        .gap_3()
        .child(how)
        .child(
            ui::h_flex()
                .gap_2()
                .items_start()
                .child(ui::mono(text.clone(), theme).flex_1().min_w_0().id("outside-snippet").aria_label("Config"))
                .child(
                    ui::CopyButton::new("outside-snippet-copy")
                        .value(text)
                        .accessibility_label("Copy the config"),
                ),
        )
        .child(div().text_color(theme.muted_foreground).child(
            "It holds no secret: SkyeLab keeps this app's token itself. When the app first connects, SkyeLab asks you \
             to allow it.",
        ))
        .when(matches!(kind, Kind::ClaudeCode | Kind::Codex), |d| {
            let tool = if kind == Kind::Codex { "codex" } else { "claude" };
            d.child(div().text_color(theme.muted_foreground).child(format!(
                "Connected this app for {} before? Remove the old entry first: {tool} mcp remove {}",
                account_label(&account, accounts),
                clients::shell_word(&server)
            )))
        })
        .into_any_element()
}
