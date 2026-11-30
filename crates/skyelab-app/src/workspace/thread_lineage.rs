//! A thread's links to the threads it delegated: what its details card's Subagents rows say of each.

use super::ThreadView;
use crate::ui::Status;
use gpui::{Entity, SharedString};

/// A thread this one delegated, listed under Subagents in the details card.
#[derive(Debug, Clone, PartialEq)]
pub struct ChildLink {
    pub id: i64,
    pub title: SharedString,
    pub status: crate::ui::Status,
    /// When it was created, for how long it has run.
    pub started_ms: i64,
    /// What it waits on the user for, while its view is open here.
    pub ask: Option<crate::workspace::panels::Ask>,
    /// When its last turn ended in success (none after it), for how long it ran.
    pub ended_ms: Option<i64>,
    /// What its turns cost, when known.
    pub cost_usd: Option<f64>,
}

/// A running (or starting) child: its row's time moves.
pub(in crate::workspace) fn is_running(status: Status) -> bool {
    matches!(status, Status::Starting | Status::Running)
}

/// The card's section of spawned children (T3 calls them subagents), with how many run.
pub(in crate::workspace) fn subagents_title(children: &[ChildLink]) -> String {
    match children.iter().filter(|c| is_running(c.status)).count() {
        0 => "Subagents".into(),
        n => format!("Subagents · {n} running"),
    }
}

/// What a Subagents row says after the child's title, as T3's: a running child's elapsed time (`12s`, `3m`), after
/// what it waits on the user for (`Approval · 12s`); else how it ended, a finished one with how long it ran and what
/// it cost (`Done · 3m · $0.62`) where known.
pub(in crate::workspace) fn lineage_trailing(c: &ChildLink, now_ms: i64) -> String {
    if is_running(c.status) {
        let ran = crate::ui::elapsed_compact(now_ms - c.started_ms);
        return match c.ask {
            Some(ask) => format!("{} · {ran}", ask.label()),
            None => ran,
        };
    }
    match c.status.badge() {
        Some((_, word)) => word.to_owned(),
        None if c.status == Status::Idle => {
            let mut parts = vec!["Done".to_owned()];
            parts.extend(
                c.ended_ms
                    .map(|end| crate::ui::elapsed_compact(end - c.started_ms)),
            );
            // An agent that reports no cost (Codex) says $0.00, which reads as free.
            let cost = c.cost_usd.filter(|usd| *usd > 0.0);
            parts.extend(cost.map(crate::workspace::usage_page_render::usd));
            parts.join(" · ")
        }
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

/// Thread `id`'s links to its children, as stored: a child whose last turn finished reads Done whatever word its
/// row kept (`exited` for an agent that ended on its own while idle), with when it finished and what it cost.
pub(in crate::workspace) fn load_links(
    store: &skyelab_store::Store,
    id: i64,
) -> anyhow::Result<Vec<ChildLink>> {
    let kids = store.child_threads(id)?;
    let costs = store.thread_costs(&kids.iter().map(|t| t.id).collect::<Vec<_>>())?;
    kids.into_iter()
        .map(|t| {
            let ended_ms = store.finished_at(t.id)?;
            Ok(ChildLink {
                id: t.id,
                status: child_status(
                    Status::parse(&t.status),
                    ended_cleanly(&t) || ended_ms.is_some(),
                ),
                started_ms: t.created_at,
                cost_usd: costs.get(&t.id).copied(),
                ended_ms,
                title: t.title.into(),
                ask: None,
            })
        })
        .collect()
}

/// When the view's last turn ended in success with nothing sent after it, and what its turns cost; `None` for a view
/// whose rows aren't loaded (its link keeps what the store said).
fn view_end(v: &ThreadView) -> Option<(Option<i64>, f64)> {
    use crate::workspace::thread_model::Item;
    let last = v.items.iter().rev().find_map(|i| match i {
        Item::Prompt(_) | Item::Steer(_) => Some(None),
        Item::Done {
            is_error, at_ms, ..
        } => Some(at_ms.filter(|_| !is_error)),
        _ => None,
    })?;
    let cost = v
        .items
        .iter()
        .map(|i| match i {
            Item::Done { cost_usd, .. } => *cost_usd,
            _ => 0.0,
        })
        .sum();
    Some((last, cost))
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
    // This runs on every notify of an open view (each streamed delta of its parent too), so a stopped child's rows
    // are walked only when its link still says running or has no cost yet; otherwise the link's own end stands.
    let link = parent.read(cx).children.iter().find(|l| l.id == id);
    let stale = link.is_none_or(|l| is_running(l.status) || l.cost_usd.is_none());
    let kept_end = link.is_some_and(|l| l.ended_ms.is_some());
    let end = (stale && !is_running(c.live_status()))
        .then(|| view_end(c))
        .flatten();
    let finished = end.map_or(kept_end, |(at, _)| at.is_some());
    let (status, ask) = (
        child_status(
            c.row_status(),
            c.thread.as_ref().is_some_and(ended_cleanly) || finished,
        ),
        crate::workspace::thread_rows::waiting_ask(c),
    );
    parent.update(cx, |p, cx| {
        let Some(link) = p.children.iter_mut().find(|l| l.id == id) else {
            return;
        };
        let mut new = ChildLink {
            status,
            ask,
            title: title.into(),
            ..link.clone()
        };
        if let Some((at, cost)) = end {
            (new.ended_ms, new.cost_usd) = (at, Some(cost));
        }
        if *link != new {
            *link = new;
            cx.notify();
        }
    });
}
