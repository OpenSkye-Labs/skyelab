//! A thread's analytics events (`crate::analytics`): its turns' ends and failures, the agent's permission asks and
//! the user's answers. Only fixed values leave here: the provider, the model family, kinds, times, tokens and cost.

use super::ThreadView;
use super::thread_model::{Item, Record};
use crate::analytics::track;
use skyelab_agent::{Decision, Event};
use skyelab_core::analytics::{self as a, Event as Tracked, Failure, Turn};

impl ThreadView {
    /// Tracks what `record` (just shown) says about the turn.
    pub(super) fn track_record(&mut self, record: &Record) {
        let Some(provider) = self.provider() else {
            return;
        };
        if matches!(record, Record::Prompt(_)) {
            self.first_token_ms = None;
        }
        let Record::Agent(event) = record else {
            return;
        };
        match event {
            Event::Delta { .. } if self.first_token_ms.is_none() => {
                self.first_token_ms = self.turn_started_ms.map(|s| crate::ui::now_ms() - s);
            }
            Event::Permission { tool, .. } => track(Tracked::PermissionAsked {
                provider,
                tool: a::tool_kind(tool),
            }),
            Event::Result {
                is_error,
                duration_ms,
                prompts,
                result,
                ..
            } => {
                let ttft = self.first_token_ms.take();
                if *prompts == 0 {
                    return; // a background wake, not a turn the user sent
                }
                if *is_error {
                    // Codex says SessionGone first; the error result that follows says nothing of it.
                    let failure = if self.rerun.is_some() {
                        Failure::MissingSession
                    } else {
                        failure_of(event, result.as_deref().unwrap_or_default())
                    };
                    return track(Tracked::TurnFailed {
                        provider,
                        failure,
                        duration_ms: *duration_ms,
                    });
                }
                let (cost, usage) = match self
                    .items
                    .iter()
                    .rev()
                    .find(|i| matches!(i, Item::Done { .. }))
                {
                    Some(Item::Done {
                        cost_usd, usage, ..
                    }) => (Some(*cost_usd), *usage),
                    _ => (None, None),
                };
                track(Tracked::TurnCompleted(Turn {
                    provider,
                    model_family: a::model_family(
                        self.composer.reported_model.as_deref().unwrap_or_default(),
                    ),
                    duration_ms: *duration_ms,
                    ttft_ms: ttft.and_then(|t| u64::try_from(t).ok()),
                    tokens_in: usage.map(|u| u.input),
                    tokens_out: usage.map(|u| u.output),
                    cost_usd: cost.filter(|c| *c > 0.0),
                    first_in_install: false,
                }));
            }
            _ => {}
        }
    }

    /// Tracks the agent dying mid-turn (no result came).
    pub(super) fn track_crash(&self) {
        if let Some(provider) = self.provider() {
            track(Tracked::TurnFailed {
                provider,
                failure: Failure::Crash,
                duration_ms: 0,
            });
        }
    }

    /// Tracks the user's answer to permission ask `id`.
    pub(super) fn track_answer(&self, id: &str, decision: Decision) {
        let tool = self.items.iter().find_map(|i| match i {
            Item::Approval(ap) if ap.id == id => Some(a::tool_kind(&ap.tool)),
            _ => None,
        });
        if let (Some(tool), false) = (tool, matches!(decision, Decision::Withdrawn)) {
            track(Tracked::PermissionAnswered {
                tool,
                allowed: !matches!(decision, Decision::Deny),
            });
        }
    }
}

/// Why a turn's result says it failed.
fn failure_of(event: &Event, text: &str) -> Failure {
    let t = text.to_ascii_lowercase();
    if skyelab_agent::interrupted(event) {
        Failure::Interrupted
    } else if skyelab_agent::session_gone(event) {
        Failure::MissingSession
    } else if super::thread_failure::says_signed_out(text) {
        Failure::Login
    } else if t.contains("limit") {
        Failure::Limit
    } else {
        Failure::Other
    }
}

#[cfg(all(test, unix))] // fake-claude is a shell script
#[path = "analytics_turn_test.rs"]
mod analytics_turn_test;
