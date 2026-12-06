//! The Connect dialog: pick the app and its one account, then copy the config or command it shows, and follow the
//! client it made from Not connected yet to Waiting (asking here, #124) to Allowed.

use super::outside_mcp::{OutsideLive, OutsidePrompt};
use super::outside_ui::{
    AllowOutsideApp, ClientState, ConnectOpen, ConnectOutsideApp, JustConnected, RevokeOutsideApp,
    account_label, client_state, close_prompt, connect_armed, dispatch,
};
use crate::ui::{self, ActiveTheme as _, Button, SegmentedControl, TestSupportExt as _};
use gpui::{App, SharedString, Window, div, prelude::*};
use skyelab_core::outside_clients::{self as clients, Kind};

/// The Connect dialog: pick the app and its one account, then copy the config or command it shows and follow the client
/// it made. Each row has a label, the account row lists only the accounts the chosen app runs on, and a signed-out one
/// says so (#72).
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
                .child(div().text_color(muted).child(ui::body_text(
                    "outside-no-accounts",
                    "Add an account in Settings → Providers first.",
                )))
                .into_any_element(),
            None => {
                let (set_kind, set_account) = (picked.clone(), picked.clone());
                let account_row = if accounts.is_empty() {
                    div()
                        .text_color(muted)
                        .child(ui::body_text(
                            "outside-no-account",
                            format!(
                                "No account runs {}. Add one in Settings → Providers.",
                                kind.label()
                            ),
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
                    .child(ui::body_text(
                        "outside-connect-intro",
                        "Which app, and the one account it may use. It reaches only projects bound to that account.",
                    ))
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
            Some((id, _)) if client_state(id, cx) == Some(ClientState::Waiting) => {
                let armed = connect_armed(id, cx);
                ui::dialog_footer()
                    .child(
                        Button::new("outside-connect-deny")
                            .outline()
                            .small()
                            .label("Deny")
                            .on_click(dispatch(Box::new(RevokeOutsideApp { id: id.clone() }))),
                    )
                    .child(
                        Button::new("outside-connect-allow")
                            .primary()
                            .small()
                            .label("Allow")
                            .disabled(!armed)
                            .tab_stop(armed)
                            .on_click(dispatch(Box::new(AllowOutsideApp { id: id.clone() }))),
                    )
            }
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
            .on_close(|_, _, cx| {
                cx.set_global(ConnectOpen(None));
                // Closed while it asked: the client stays waiting (Settings has Allow), not asked again this run.
                if let Some((id, _)) = cx.try_global::<JustConnected>().and_then(|j| j.0.clone())
                    && cx
                        .try_global::<OutsidePrompt>()
                        .and_then(|p| p.asking.as_ref())
                        .is_some_and(|a| a.id == id)
                {
                    close_prompt(&id, cx);
                }
            })
            .child(body)
            .footer(footer)
    });
}

pub(super) fn configured_accounts(cx: &App) -> Vec<skyelab_core::Account> {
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
    // A CLI's snippet is a command to run; an MCP app's is config to add.
    let what = if kind == Kind::Cli {
        "Command"
    } else {
        "Config"
    };
    let name = cx
        .try_global::<OutsideLive>()
        .and_then(|l| {
            super::outside_mcp::lock_clients(&l.clients)
                .find(id)
                .map(|c| c.name.clone())
        })
        .unwrap_or_default();
    let status: Option<(SharedString, gpui::Hsla)> = client_state(id, cx).map(|s| match s {
        ClientState::NotConnected => (
            "Not connected yet. SkyeLab asks you here when the app first connects.".into(),
            theme.muted_foreground,
        ),
        ClientState::Waiting => {
            // What the app says it is, as the approval prompt shows it (untrusted, cleaned).
            let reported = cx
                .try_global::<OutsidePrompt>()
                .and_then(|p| p.asking.as_ref())
                .filter(|a| a.id == id && !a.reported.is_empty())
                .map(|a| format!(" It says it is: {}.", a.reported))
                .unwrap_or_default();
            (
                format!(
                    "Waiting for your approval: {name} is asking to use SkyeLab.{reported} Only allow an app you just \
                     connected yourself."
                )
                .into(),
                theme.warning,
            )
        }
        ClientState::Allowed => (
            format!("Allowed. {name} can use SkyeLab now.").into(),
            theme.success,
        ),
    });
    ui::v_flex()
        .gap_3()
        .child(ui::body_text("outside-snippet-how", how))
        .child(
            ui::h_flex()
                .gap_2()
                .items_start()
                .child(
                    ui::mono(text.clone(), theme)
                        .flex_1()
                        .min_w_0()
                        .id("outside-snippet")
                        .role(gpui::accesskit::Role::Label)
                        .aria_label(what)
                        .test_support(),
                )
                .child(
                    ui::CopyButton::new("outside-snippet-copy")
                        .value(text)
                        .accessibility_label(format!("Copy the {}", what.to_lowercase())),
                ),
        )
        .child(div().text_color(theme.muted_foreground).child(ui::body_text(
            "outside-snippet-note",
            "It holds no secret: SkyeLab keeps this app's token itself. When the app first connects, SkyeLab asks you \
             to allow it.",
        )))
        .children(status.map(|(text, color)| {
            div()
                .id("connect-status")
                .test_support()
                .role(gpui::accesskit::Role::Status)
                .aria_label(text.clone())
                .text_color(color)
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(text)
        }))
        .when(matches!(kind, Kind::ClaudeCode | Kind::Codex), |d| {
            let tool = if kind == Kind::Codex { "codex" } else { "claude" };
            d.child(div().text_color(theme.muted_foreground).child(ui::body_text(
                "outside-remove-old",
                format!(
                    "Connected this app for {} before? Remove the old entry first: {tool} mcp remove {}",
                    account_label(&account, accounts),
                    clients::shell_word(&server)
                ),
            )))
        })
        .into_any_element()
}
