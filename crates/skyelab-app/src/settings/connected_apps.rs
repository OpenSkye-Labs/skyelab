//! Settings → Connected apps: the apps outside SkyeLab (Claude Code in a terminal, Codex, another editor) that may
//! start and drive threads through `skyelab mcp`, each for one account. Connect an app opens the dialog with its
//! config; a waiting app has Allow and Deny, an allowed one Revoke.

use super::{Settings, widgets};
use crate::ui::{self, ActiveTheme as _, Button};
use crate::workspace::outside_mcp::{OutsideLive, lock_clients};
use crate::workspace::outside_ui::{AllowOutsideApp, OutsideError, RevokeOutsideApp, open_connect};
use gpui::{Action, AnyElement, Context, SharedString, div, prelude::*};

fn act(id: String, label: &'static str, action: Box<dyn Action>) -> Button {
    Button::new(SharedString::from(id))
        .small()
        .label(label)
        .on_click(move |_, window, cx| crate::workspace::dispatch(action.boxed_clone(), window, cx))
}

impl Settings {
    pub(super) fn render_connected_apps(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let clients = cx
            .try_global::<OutsideLive>()
            .map(|l| lock_clients(&l.clients).clients.clone())
            .unwrap_or_default();
        let connect = widgets::setting(
            true,
            "Use SkyeLab in another app",
            "Let Claude Code in a terminal, Codex or another app on this Mac start and drive SkyeLab threads, for one \
             account. You allow each app when it first connects.",
            Button::new("outside-connect")
                .outline()
                .small()
                .label("Connect an app")
                .on_click(|_, window, cx| open_connect(window, cx)),
            cx,
        );
        let mut rows = vec![connect];
        if clients.is_empty() {
            rows.push(
                widgets::row(false, cx)
                    .child(ui::EmptyState::new("No apps connected yet").hint(
                        "Connect an app, run the command it shows, and allow the app when SkyeLab asks.",
                    ))
                    .into_any_element(),
            );
        }
        for c in &clients {
            let (badge, color) = if c.approved {
                ("Allowed", theme.success)
            } else {
                ("Waiting", theme.warning)
            };
            let row = widgets::row(false, cx)
                .id(SharedString::from(format!("outside-app-{}", c.id)))
                .role(gpui::accesskit::Role::Group)
                .aria_label(format!("{} for {}", c.name, c.account))
                .gap_3()
                .child(widgets::label(
                    &format!("{} · {}", c.name, c.account),
                    &format!("Connected {} · {}", ui::ago(now_ms(), c.created_ms), c.id),
                    cx,
                ))
                .child(ui::Pill::new(badge).color(color))
                .when(!c.approved, |r| {
                    r.child(
                        act(
                            format!("outside-allow-{}", c.id),
                            "Allow",
                            Box::new(AllowOutsideApp { id: c.id.clone() }),
                        )
                        .primary(),
                    )
                })
                .child(
                    act(
                        format!("outside-revoke-{}", c.id),
                        if c.approved { "Revoke" } else { "Deny" },
                        Box::new(RevokeOutsideApp { id: c.id.clone() }),
                    )
                    .ghost(),
                );
            rows.push(row.into_any_element());
        }
        let error = cx.try_global::<OutsideError>().and_then(|e| e.0.clone());
        ui::v_flex()
            .gap_3()
            .child(widgets::section(
                "Connected apps",
                "Apps outside SkyeLab that may start threads here. Each acts for one account, only in projects bound to \
                 it, and reaches only the threads it started.",
                rows,
                cx,
            ))
            .children(error.map(|e| div().text_color(cx.theme().danger).child(e)))
            .into_any_element()
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
