//! What the user sees of apps outside SkyeLab: the approval dialog a waiting client's first connection raises, where a
//! client stands (not connected, waiting, allowed), and the actions behind their buttons (and Settings → Connected
//! apps), so SKYELAB_VERIFY_ACTIONS can drive them. The Connect dialog itself is in `outside_connect`.

use super::Workspace;
use super::outside_mcp::{OutsideLive, OutsidePrompt};
use crate::ui::{self, ActiveTheme as _, Button, TestSupportExt as _};
use gpui::{Action, App, Context, Global, Window, div, prelude::*};
use skyelab_core::outside_clients::Kind;
use std::time::Duration;

use super::outside_connect::configured_accounts;
pub(crate) use super::outside_connect::open_connect;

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

/// The window whose Connect dialog is open: that dialog asks about the client it just made itself, so no approval
/// prompt stacks on it (#124).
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

/// Where a connected app stands (#124): made but never called, called and waiting for the user, or allowed. `None`
/// when the client is gone (denied, revoked).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ClientState {
    NotConnected,
    Waiting,
    Allowed,
}

pub(crate) fn client_state(id: &str, cx: &App) -> Option<ClientState> {
    let live = cx.try_global::<OutsideLive>()?;
    let approved = super::outside_mcp::lock_clients(&live.clients)
        .find(id)?
        .approved;
    let seen = cx
        .try_global::<OutsidePrompt>()
        .is_some_and(|p| p.seen.contains(id));
    Some(match (approved, seen) {
        (true, _) => ClientState::Allowed,
        (false, true) => ClientState::Waiting,
        (false, false) => ClientState::NotConnected,
    })
}

/// The window whose open Connect dialog made client `id`: it asks about that client itself.
/// When the open Connect dialog made client `id` (and its window is still there): redraws it once its Allow arms
/// (ARM after the client's first call), and says so, so the caller asks there instead of opening the prompt.
pub(super) fn rearm_connect(id: &str, window: &mut Window, cx: &mut App) -> bool {
    let Some(connect) = connect_window_for(id, cx) else {
        return false;
    };
    // This window is mid-update, so it can't be updated by handle: refresh it directly.
    if connect == window.window_handle() {
        window.refresh();
    } else if connect.update(cx, |_, window, _| window.refresh()).is_err() {
        cx.set_global(ConnectOpen(None)); // its window closed without closing the dialog
        return false;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(ARM).await;
        let _ = connect.update(cx, |_, window, _| window.refresh());
    })
    .detach();
    true
}

/// Whether the Connect dialog's Allow for `id` may be pressed: ARM after that client's first call.
pub(super) fn connect_armed(id: &str, cx: &App) -> bool {
    cx.try_global::<OutsidePrompt>()
        .and_then(|p| p.first_seen.get(id))
        .is_some_and(|at| at.elapsed() >= ARM)
}

pub(super) fn connect_window_for(id: &str, cx: &App) -> Option<gpui::AnyWindowHandle> {
    let made = cx
        .try_global::<JustConnected>()
        .and_then(|j| j.0.as_ref())
        .is_some_and(|(made, _)| made == id);
    cx.try_global::<ConnectOpen>()
        .and_then(|c| c.0)
        .filter(|_| made)
}

pub(super) fn dispatch(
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
        let in_connect = connect_window_for(&a.id, cx).is_some();
        let failed = self.approve_outside_app(&a.id, cx).err();
        self.outside_result(failed, cx);
        // The Connect dialog that asked stays to say "Allowed"; the approval prompt closes.
        if !in_connect {
            ui::close_dialog(window, cx);
        }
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
        // One dialog at a time: the Connect dialog that made this app asks about it itself, where the user is
        // looking (#124); its Allow arms as the prompt's does. Another client's call gets the prompt.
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
pub(super) fn close_prompt(id: &str, cx: &mut App) {
    let prompt = cx.default_global::<OutsidePrompt>();
    if prompt.asking.as_ref().is_some_and(|a| a.id == id) {
        prompt.asking = None;
    }
    prompt.dismissed.insert(id.to_owned());
}
