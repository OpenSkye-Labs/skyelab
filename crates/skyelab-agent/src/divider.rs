//! A thread's lifecycle dividers (T3's centered pill rows): a new session, a model or effort change, a compaction and
//! a fork. Stored as [`crate::Event::Divider`] in the agent rows, so the store schema is unchanged; a build that
//! doesn't know them can't read those rows (local loads skip them). An interrupted turn is its own row
//! ([`crate::timeline::Item::Interrupted`]).

use crate::timeline::{Item, Items};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Divider {
    /// A new agent session started in this thread (`/clear`, #328, will store it; nothing does yet).
    NewSession,
    /// The next turn runs on another model or effort than the last one.
    ModelSwitch { from: ModelPick, to: ModelPick },
    /// The agent compacted its context, from `before` to `after` tokens when it said.
    Compacted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        before: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<u64>,
    },
    /// The history above was copied from the thread this one forked.
    Forked,
}

/// A model and effort as the composer named them ("Opus 4.6", "High"), so every client draws the same words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPick {
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

impl Divider {
    /// The pill's words. A switch names only what changed ("Opus 4.6 → Sonnet 4.6", "High → Low").
    pub fn label(&self) -> String {
        match self {
            Divider::NewSession => "New session".into(),
            Divider::Forked => "Forked from conversation".into(),
            Divider::Compacted {
                before: Some(b),
                after: Some(a),
            } => format!("Context compacted {} → {} tokens", tokens(*b), tokens(*a)),
            Divider::Compacted { .. } => "Context compacted".into(),
            Divider::ModelSwitch { from, to } => {
                let model = from.model != to.model;
                let effort = from.effort != to.effort;
                let side = |p: &ModelPick| {
                    let m = model.then_some(p.model.as_str());
                    let e = effort.then(|| p.effort.as_deref().unwrap_or("Default"));
                    m.into_iter().chain(e).collect::<Vec<_>>().join(" ")
                };
                format!("{} → {}", side(from), side(to))
            }
        }
    }
}

fn tokens(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..10_000 => format!("{:.1}k", n as f64 / 1000.0).replace(".0k", "k"),
        _ => format!("{}k", (n + 500) / 1000),
    }
}

/// Adds the divider row. Switches in a row (picks changed back and forth between turns) merge into one, and one that
/// ends where it started leaves no row. Returns the first changed index.
pub(crate) fn push(items: &mut Items, divider: &Divider) -> Option<usize> {
    if let Divider::ModelSwitch { from, to } = divider
        && from == to
    {
        return None; // two picks with the same words: nothing a reader could see changed
    }
    if let (
        Divider::ModelSwitch { to, .. },
        Some(Item::Divider(Divider::ModelSwitch { from, to: last })),
    ) = (divider, items.last_mut())
    {
        if from == to {
            items.remove(items.len() - 1..items.len());
            return Some(items.len());
        }
        *last = to.clone();
        return Some(items.len() - 1);
    }
    items.push(Item::Divider(divider.clone()));
    Some(items.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(model: &str, effort: Option<&str>) -> ModelPick {
        ModelPick {
            model: model.into(),
            effort: effort.map(Into::into),
        }
    }

    #[test]
    fn labels_name_only_what_changed() {
        let switch = |a, b| Divider::ModelSwitch { from: a, to: b }.label();
        assert_eq!(
            switch(
                pick("Opus 4.6", Some("High")),
                pick("Sonnet 4.6", Some("High"))
            ),
            "Opus 4.6 → Sonnet 4.6"
        );
        assert_eq!(
            switch(
                pick("Opus 4.6", Some("High")),
                pick("Opus 4.6", Some("Low"))
            ),
            "High → Low"
        );
        assert_eq!(
            switch(pick("Opus 4.6", None), pick("Sonnet 4.6", Some("High"))),
            "Opus 4.6 Default → Sonnet 4.6 High"
        );
        let compacted = |before, after| Divider::Compacted { before, after }.label();
        assert_eq!(
            compacted(Some(27_445), Some(1_192)),
            "Context compacted 27k → 1.2k tokens"
        );
        assert_eq!(
            compacted(Some(5_000), Some(950)),
            "Context compacted 5k → 950 tokens"
        );
        assert_eq!(compacted(Some(5_000), None), "Context compacted");
        assert_eq!(Divider::NewSession.label(), "New session");
        assert_eq!(Divider::Forked.label(), "Forked from conversation");
    }
}
