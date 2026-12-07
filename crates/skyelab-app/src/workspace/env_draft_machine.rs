//! The composer's machine picker on a new thread (T3's BranchToolbarEnvironmentSelector): the footer's machine chip
//! lists every connected machine that holds a project of the same name, and picking one moves the draft there, its
//! text kept. Once the first message is sent the thread is that machine's: the chip is a plain label again.

use crate::environment::ConnState;
use crate::workspace::Workspace;
use crate::workspace::center::Page;
use crate::workspace::env_mode::NewThreadOn;
use crate::workspace::thread::ThreadView;
use gpui::{Action, AnyElement, Context, SharedString, Window};

/// One machine a new thread's project is on: `host` `None` is this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DraftMachine {
    pub host: Option<String>,
    pub label: SharedString,
    pub project_id: i64,
}

/// Moves the shown draft to `host`'s project `id` (`None`: this machine's), keeping what was typed.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct PickDraftMachine {
    pub host: Option<String>,
    pub id: i64,
}

impl Workspace {
    /// The machines holding a project named `name`: this one first, then each connected saved machine.
    pub(in crate::workspace) fn draft_machines(
        &self,
        name: &str,
        cx: &gpui::App,
    ) -> Vec<DraftMachine> {
        let here = self
            .projects
            .iter()
            .find(|p| p.name == name)
            .map(|p| DraftMachine {
                host: None,
                label: crate::workspace::thread::composer::machine_name()
                    .unwrap_or_else(|| "This machine".into())
                    .into(),
                project_id: p.id,
            });
        let there = self.env.linked.iter().filter_map(|l| {
            let e = l.env.read(cx);
            let p = e.projects.iter().find(|p| p.name == name)?;
            (e.state == ConnState::Connected).then(|| DraftMachine {
                host: Some(e.host.clone()),
                label: crate::workspace::env_linked::short(&e.host),
                project_id: p.id,
            })
        });
        here.into_iter().chain(there).collect()
    }

    /// Hands a shown draft the machines it may move to (none once it was sent).
    pub(in crate::workspace) fn offer_draft_machines(
        &self,
        view: &gpui::Entity<ThreadView>,
        cx: &mut gpui::App,
    ) {
        let name = view.read(cx).project_name.clone();
        let machines = match view.read(cx).is_draft() {
            true => self.draft_machines(&name, cx),
            false => Vec::new(),
        };
        view.update(cx, |v, cx| {
            if v.composer.machines != machines {
                v.composer.machines = machines;
                cx.notify();
            }
        });
    }

    pub(in crate::workspace) fn pick_draft_machine(
        &mut self,
        a: &PickDraftMachine,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let old = match &self.page {
            Page::Thread(v) | Page::RemoteThread(v) => v.upgrade(),
            _ => None,
        };
        // Only a draft moves: a sent thread belongs to its machine.
        let Some(old) = old.filter(|v| v.read(cx).is_draft()) else {
            return;
        };
        let picked = |v: &ThreadView, cx: &gpui::App| {
            let host = v.remote_env().map(|e| e.read(cx).host.clone());
            host == a.host && v.project_id == a.id
        };
        if picked(old.read(cx), cx) {
            return;
        }
        let text = old.read(cx).prompt.read(cx).value().to_string();
        // The text and files move: the old draft's saved copy is cleared now, or a new draft here would bring it back.
        let files = old.update(cx, |v, cx| {
            v.set_prompt("", window, cx);
            let files = (
                std::mem::take(&mut v.composer.attachments),
                std::mem::take(&mut v.composer.contexts),
            );
            if v.remote.is_none() {
                v.save_draft(cx);
            }
            files
        });
        match &a.host {
            None => self.new_thread_in(&crate::workspace::NewThreadIn { id: a.id }, window, cx),
            Some(host) => self.new_thread_on(
                &NewThreadOn {
                    host: host.clone(),
                    id: a.id,
                },
                window,
                cx,
            ),
        }
        let new = match &self.page {
            Page::Thread(v) | Page::RemoteThread(v) => v.upgrade(),
            _ => None,
        };
        let Some(new) = new.filter(|v| picked(v.read(cx), cx)) else {
            // The machine or project went away meanwhile: what was typed stays where it was.
            old.update(cx, |v, cx| {
                (v.composer.attachments, v.composer.contexts) = files;
                v.set_prompt(text, window, cx); // after its chips, so their markers draw as chips
            });
            return;
        };
        new.update(cx, |v, cx| {
            v.composer.attachments.extend(files.0);
            v.composer.contexts.extend(files.1);
            v.set_prompt(text, window, cx); // after its chips, so their markers draw as chips
        });
        // The old draft goes: a remote one from its machine's tabs, a local one as a closed tab.
        if old.read(cx).remote.is_some() {
            self.env.tabs.retain(|(t, _)| *t != old);
        } else {
            self.close_thread(&old, window, cx);
        }
        self.offer_draft_machines(&new, cx);
    }
}

impl ThreadView {
    /// Nothing sent yet: neither a row here nor a thread on another machine, and no send under way.
    pub(in crate::workspace) fn is_draft(&self) -> bool {
        let remote_sent = self
            .remote
            .as_ref()
            .is_some_and(|r| r.thread_id.is_some() || r.sending);
        self.thread.is_none() && !remote_sent && !self.starting && !self.is_side_chat()
    }

    /// The footer's machine chip as a picker, when the draft could run on more than one machine.
    pub(in crate::workspace) fn render_machine_pick(
        &self,
        label: SharedString,
    ) -> Option<AnyElement> {
        use crate::ui::{Button, Icon, SkyeIcon};
        use gpui::IntoElement as _;
        if self.composer.machines.len() < 2 || !self.is_draft() {
            return None;
        }
        let here = self.remote_env().is_none();
        let current = self.composer.machines.iter().position(|m| {
            m.host.is_none() == here
                && m.project_id == self.project_id
                && (here || Some(&m.label) == Some(&label))
        });
        let machines = self.composer.machines.clone();
        Some(
            Button::new("footer-machine-pick")
                .ghost()
                .small()
                .icon(Icon::new(SkyeIcon::Monitor))
                .label(label.clone())
                .dropdown_caret(true)
                .accessibility_label(format!("Machine: {label}"))
                .tooltip("Where this thread runs: pick before the first message")
                .dropdown_menu_with_anchor(gpui::Anchor::BottomLeft, move |mut menu, _, _| {
                    menu = menu.checks_right().label("Run on");
                    for (i, m) in machines.iter().enumerate() {
                        let action = PickDraftMachine {
                            host: m.host.clone(),
                            id: m.project_id,
                        };
                        menu = menu.menu_with_check(
                            m.label.clone(),
                            Some(i) == current,
                            Box::new(action),
                        );
                    }
                    menu
                })
                .into_any_element(),
        )
    }
}
