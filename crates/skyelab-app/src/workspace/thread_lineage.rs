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
    /// When its current run began (its creation, or the turn a follow-up started), for a running row's time.
    pub started_ms: i64,
    /// What it waits on the user for, while its view is open here.
    pub ask: Option<crate::workspace::panels::Ask>,
    /// When its last turn ended in success, with nothing sent since: it is done. `None` while that isn't known.
    pub ended_ms: Option<i64>,
    /// How long its turns ran in all, once it is done.
    pub ran_ms: Option<i64>,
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
            parts.extend(c.ran_ms.map(crate::ui::elapsed_compact));
            // An agent that reports no cost (Codex) says $0.00, which reads as free.
            let cost = c.cost_usd.filter(|usd| *usd > 0.0);
            parts.extend(cost.map(crate::workspace::usage_page_render::usd));
            parts.join(" · ")
        }
        None => "Stopped".to_owned(),
    }
}

/// A child's status on its row: an agent that is gone (stored `stopped` or `exited`, read as Stopped) after its last
/// turn finished reads Done (Idle).
pub(in crate::workspace) fn child_status(status: Status, finished: bool) -> Status {
    match status {
        Status::Stopped if finished => Status::Idle,
        s => s,
    }
}

/// Thread `id`'s links to its children, as stored, each with when it finished, how long it ran and what it cost.
pub(in crate::workspace) fn load_links(
    store: &skyelab_store::Store,
    id: i64,
) -> anyhow::Result<Vec<ChildLink>> {
    let kids = store.child_threads(id)?;
    let costs = store.thread_costs(&kids.iter().map(|t| t.id).collect::<Vec<_>>())?;
    kids.into_iter()
        .map(|t| {
            let finished = store.finished_at(t.id)?;
            Ok(ChildLink {
                id: t.id,
                status: child_status(Status::parse(&t.status), finished.is_some()),
                started_ms: t.created_at,
                cost_usd: costs.get(&t.id).copied(),
                ended_ms: finished.map(|(at, _)| at),
                ran_ms: finished.map(|(_, ran)| ran),
                title: t.title.into(),
                ask: None,
            })
        })
        .collect()
}

/// When the view's last turn ended in success with nothing sent since (`Some(None)`: something was sent, or that turn
/// failed); `None` while its rows aren't loaded. Reads back only to the last prompt or turn end.
fn last_end(v: &ThreadView) -> Option<Option<i64>> {
    use crate::workspace::thread_model::Item;
    v.items.iter().rev().find_map(|i| match i {
        Item::Prompt(_) | Item::Steer(_) => Some(None),
        Item::Done {
            is_error, at_ms, ..
        } => Some(at_ms.filter(|_| !is_error)),
        _ => None,
    })
}

/// How long the view's turns ran in all, and what they cost.
fn totals(v: &ThreadView) -> (i64, f64) {
    v.items.iter().fold((0, 0.0), |(ran, cost), i| match i {
        crate::workspace::thread_model::Item::Done {
            duration_ms,
            cost_usd,
            ..
        } => (
            ran + i64::try_from(*duration_ms).unwrap_or(0),
            cost + cost_usd,
        ),
        _ => (ran, cost),
    })
}

/// Copies `child`'s status, ask, title, run start and end into `parent`'s link to it, redrawing the parent only when
/// one changed.
pub(super) fn copy_link(
    child: &Entity<ThreadView>,
    parent: &Entity<ThreadView>,
    cx: &mut gpui::App,
) {
    let c = child.read(cx);
    let Some((id, title)) = c.thread.as_ref().map(|t| (t.id, t.title.clone())) else {
        return;
    };
    let Some(link) = parent.read(cx).children.iter().find(|l| l.id == id) else {
        return; // the parent's links are still loading
    };
    let mut new = ChildLink {
        title: title.into(),
        ask: crate::workspace::thread_rows::waiting_ask(c),
        ..link.clone()
    };
    if is_running(c.live_status()) {
        new.started_ms = c.turn_started_ms.unwrap_or(new.started_ms);
    } else {
        match last_end(c) {
            // This runs on every notify of an open view (each streamed delta of its parent too): the whole rows are
            // read only when a newer turn finished.
            Some(Some(at)) if new.ended_ms != Some(at) => {
                let (ran, cost) = totals(c);
                (new.ended_ms, new.ran_ms, new.cost_usd) = (Some(at), Some(ran), Some(cost));
            }
            Some(Some(_)) => {}
            Some(None) => (new.ended_ms, new.ran_ms) = (None, None),
            None => {} // rows not loaded: what the store said stands
        }
    }
    new.status = child_status(c.row_status(), new.ended_ms.is_some());
    parent.update(cx, |p, cx| {
        if let Some(link) = p.children.iter_mut().find(|l| l.id == id)
            && *link != new
        {
            *link = new;
            cx.notify();
        }
    });
}
