//! A thread's links to the threads it delegated: what its details card's Lineage rows say of each.

use super::ThreadView;
use crate::ui::Status;
use gpui::{Entity, SharedString};

/// A thread this one delegated, listed under Lineage in the details card.
#[derive(Debug, Clone, PartialEq)]
pub struct ChildLink {
    pub id: i64,
    pub title: SharedString,
    pub status: crate::ui::Status,
    /// When it was created, for how long it has run.
    pub started_ms: i64,
    /// What it waits on the user for, while its view is open here.
    pub ask: Option<crate::workspace::panels::Ask>,
}

/// A running (or starting) child is listed under Lineage; the rest are previous agents.
pub(in crate::workspace) fn is_running(status: Status) -> bool {
    matches!(status, Status::Starting | Status::Running)
}

/// What a Lineage row says after the child's title, as T3's: a running child's elapsed time (`12s`, `3m`), what it
/// waits on the user for, else how it ended (`Done` once its turn finished, as the sidebar says).
pub(in crate::workspace) fn lineage_trailing(c: &ChildLink, now_ms: i64) -> String {
    if let Some(ask) = c.ask.filter(|_| is_running(c.status)) {
        return ask.label().to_owned();
    }
    if is_running(c.status) {
        return crate::ui::elapsed_compact(now_ms - c.started_ms);
    }
    match c.status.badge() {
        Some((_, word)) => word.to_owned(),
        None if c.status == Status::Idle => "Done".to_owned(),
        None => "Stopped".to_owned(),
    }
}

/// A child's Lineage status: one that ended cleanly after a session reads Done (Idle), as quitting stores a
/// finished child `stopped`.
pub(in crate::workspace) fn child_status(status: Status, ended_cleanly: bool) -> Status {
    match status {
        Status::Stopped if ended_cleanly => Status::Idle,
        s => s,
    }
}

/// Stored `stopped` (not `exited`, which `Status::parse` also reads as Stopped) after a session.
fn ended_cleanly(t: &skyelab_store::Thread) -> bool {
    t.status == "stopped" && t.agent_session_id.is_some()
}

/// [`child_status`] of a stored child row, as a parent loads its links.
pub(in crate::workspace) fn link_status(t: &skyelab_store::Thread) -> Status {
    child_status(Status::parse(&t.status), ended_cleanly(t))
}

/// Copies `child`'s status, ask and title into `parent`'s link to it, redrawing the parent only when one changed.
pub(super) fn copy_link(
    child: &Entity<ThreadView>,
    parent: &Entity<ThreadView>,
    cx: &mut gpui::App,
) {
    let c = child.read(cx);
    let Some((id, title)) = c.thread.as_ref().map(|t| (t.id, t.title.clone())) else {
        return;
    };
    let (status, ask) = (
        child_status(c.row_status(), c.thread.as_ref().is_some_and(ended_cleanly)),
        crate::workspace::thread_rows::waiting_ask(c),
    );
    parent.update(cx, |p, cx| {
        if let Some(link) = p.children.iter_mut().find(|l| l.id == id)
            && (link.status, link.ask, link.title.as_ref()) != (status, ask, title.as_str())
        {
            (link.status, link.ask, link.title) = (status, ask, title.into());
            cx.notify();
        }
    });
}
