//! The approval state shared by every window: which waiting client is being asked about, which were dismissed, and
//! which have called this run.

use super::Workspace;
use super::outside_mcp::lock_clients;
use gpui::{App, Context, Global, Window};
use skyelab_core::outside_clients as clients;
use std::collections::HashSet;

/// The approval the front window asks about, and the clients whose dialog the user closed this run.
#[derive(Default)]
pub(crate) struct OutsidePrompt {
    pub asking: Option<Asking>,
    pub dismissed: HashSet<String>,
    /// Waiting clients that have called this run (Settings → Connected apps says "Not connected yet" until then).
    pub seen: HashSet<String>,
    /// When each waiting client first called: the Connect dialog's Allow arms from its own client's call, whoever
    /// holds the prompt.
    pub first_seen: std::collections::HashMap<String, std::time::Instant>,
}

#[derive(Clone)]
pub(crate) struct Asking {
    pub id: String,
    pub name: String,
    pub account: String,
    /// What the app said about itself (`clientInfo`), cleaned; untrusted.
    pub reported: String,
    pub shown_at: std::time::Instant,
}

impl Global for OutsidePrompt {}

/// No other client's prompt is up, and this one wasn't closed this run.
pub(super) fn prompt_free(id: &str, cx: &App) -> bool {
    cx.try_global::<OutsidePrompt>()
        .is_none_or(|p| !p.dismissed.contains(id) && p.asking.is_none())
}

impl Workspace {
    /// A waiting client said hello: ask the user (the dialog in this window), unless they closed its dialog this run.
    pub(super) fn outside_hello(
        &mut self,
        id: &str,
        reported: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok(live) = self.outside_live(cx) else {
            return;
        };
        let Some(client) = lock_clients(&live.clients)
            .find(id)
            .filter(|c| !c.approved)
            .cloned()
        else {
            return;
        };
        let prompt = cx.default_global::<OutsidePrompt>();
        prompt.seen.insert(id.to_owned());
        prompt
            .first_seen
            .entry(id.to_owned())
            .or_insert_with(std::time::Instant::now);
        // The Connect dialog that made it asks itself; it redraws when its Allow arms.
        if super::outside_ui::rearm_connect(id, window, cx) {
            if prompt_free(id, cx) {
                cx.default_global::<OutsidePrompt>().asking = Some(Asking {
                    id: client.id,
                    name: client.name,
                    account: client.account,
                    reported: clients::clean_name(reported),
                    shown_at: std::time::Instant::now(),
                });
            }
            cx.notify();
            return;
        }
        let prompt = cx.default_global::<OutsidePrompt>();
        if prompt.dismissed.contains(id) || prompt.asking.is_some() {
            return;
        }
        prompt.asking = Some(Asking {
            id: client.id,
            name: client.name,
            account: client.account,
            reported: clients::clean_name(reported),
            shown_at: std::time::Instant::now(),
        });
        self.show_outside_prompt(window, cx);
        cx.notify();
    }
}
