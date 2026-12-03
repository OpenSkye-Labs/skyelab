//! A saved machine's thread row in the one sidebar, built from what that machine lists (protocol 1.4 adds the pin and
//! reply preview; an older one sends neither), and where it lists (pinned, working, by day, the shelves).

use super::env_linked::OpenLinkedThread;
use super::panels::{RowAccount, RowCard, RowMarks, SidebarItem};
use super::thread_list::preview_text;
use crate::environment::RemoteEnv;
use crate::ui::Status;
use gpui::SharedString;
use skyelab_client::Thread;
use std::collections::HashMap;

/// Where another machine's thread row lists: 0 pinned, 1 working, 2 the rest, 3 snoozed, 4 settled. T3's order: only
/// working beats a shelf, and a shelf beats the pin.
pub(super) fn remote_slot(t: &Thread, working: bool, now: i64) -> usize {
    if !working && skyelab_core::snooze::is_asleep(t.snoozed_until, now) {
        3
    } else if !working && t.settled_at.is_some() {
        4
    } else if t.pinned {
        0
    } else if working {
        1
    } else {
        2
    }
}

/// A thread's account as the row badge shows it: the remote's label, else its id. Only id and label are drawn; the
/// folder is the other machine's, so none is given.
fn account_of(t: &Thread) -> RowAccount {
    RowAccount::Bound(skyelab_core::Account {
        id: t.account_id.clone(),
        label: t
            .account_label
            .clone()
            .unwrap_or_else(|| t.account_id.clone()),
        provider: Default::default(),
        config_dir: Default::default(),
        gh_config_dir: None,
        ssh_agent: false,
    })
}

/// A saved machine's thread row and its marks. Its action opens it in place, on that machine's connection.
pub(super) fn remote_row(
    env: &RemoteEnv,
    names: &HashMap<i64, &skyelab_client::Project>,
    t: &Thread,
    selected: bool,
) -> (SidebarItem, RowMarks) {
    let project: SharedString = names
        .get(&t.project_id)
        .map(|p| p.name.clone().into())
        .unwrap_or_default();
    let card = RowCard {
        title: t.title.clone().into(),
        project: project.clone(),
        path: names
            .get(&t.project_id)
            .map(|p| p.path.clone().into())
            .unwrap_or_default(),
        account: Some(account_of(t)),
        binding: Some(format!("Runs on {}", env.host).into()),
        created_ms: t.created_at,
        updated_ms: t.updated_at,
        ..RowCard::default()
    };
    let marks = RowMarks {
        pinned: t.pinned,
        preview: t
            .preview
            .as_deref()
            .map(preview_text)
            .filter(|p| !p.is_empty())
            .map(|p| (p.into(), Vec::new())),
        card: Some(std::rc::Rc::new(card)),
        shelf: Some(super::panels::RowShelf {
            id: t.id,
            settled: t.settled_at.is_some(),
            snoozed_until: t.snoozed_until,
            host: Some(env.host.clone().into()),
        }),
        ..RowMarks::default()
    };
    let item = SidebarItem {
        id: format!("linked-{}-{}", env.host, t.id).into(),
        label: t.title.clone().into(),
        selected,
        action: Box::new(OpenLinkedThread {
            host: env.host.clone(),
            id: t.id,
        }),
        status: Some(Status::parse(&t.status)),
        updated_ms: Some(t.updated_at),
        account: Some(account_of(t)),
        project: Some(project),
    };
    (item, marks)
}
