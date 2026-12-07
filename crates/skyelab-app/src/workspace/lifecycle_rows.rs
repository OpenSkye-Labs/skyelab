//! The timeline's lifecycle rows, drawn with the kit's one [`ui::SystemDivider`] (T3's centered pills): a new session,
//! a model or effort switch, a compaction, a fork, and "Run interrupted" with Retry on the last turn.

use super::thread_items::ItemsView;
use super::thread_model::Item;
use crate::ui;
use gpui::{AnyElement, Context, IntoElement, SharedString, div, prelude::*};
use skyelab_agent::Divider;

pub(super) fn divider(d: &Divider, key: u64) -> AnyElement {
    let icon = match d {
        Divider::NewSession => Some(ui::SkyeIcon::Clear),
        Divider::Forked => Some(ui::SkyeIcon::GitBranch),
        Divider::Compacted { .. } => Some(ui::SkyeIcon::ChevronsDownUp),
        Divider::ModelSwitch { .. } => None,
    };
    let row = ui::SystemDivider::new(("divider", key), d.label());
    div()
        .debug_selector(|| "lifecycle-divider".into())
        .child(match icon {
            Some(i) => row.icon(i),
            None => row,
        })
        .into_any_element()
}

/// The prompt Retry sends again: the turn's own, while it is the thread's last.
pub(super) fn retry_prompt(items: &[Item], ix: usize) -> Option<&str> {
    if items[ix + 1..]
        .iter()
        .any(|i| matches!(i, Item::Prompt(_) | Item::Steer(_)))
    {
        return None;
    }
    items[..ix].iter().rev().find_map(|i| match i {
        Item::Prompt(p) => Some(p.as_str()),
        _ => None,
    })
}

pub(super) fn interrupted<V: ItemsView>(
    this: &V,
    ix: usize,
    key: u64,
    cx: &mut Context<V>,
) -> AnyElement {
    let retry = this
        .retry()
        .and_then(|send| Some((send, retry_prompt(this.items(), ix)?.to_owned())));
    let row =
        ui::SystemDivider::new(("interrupted", key), "Run interrupted").icon(ui::SkyeIcon::Square);
    let row = match retry {
        Some((send, prompt)) => row.action(
            ui::Button::new(SharedString::from(format!("interrupted-retry-{key}")))
                .debug_selector(|| "interrupted-retry".into())
                .xsmall()
                .ghost()
                .label("Retry")
                .accessibility_label("Retry the interrupted turn")
                .tooltip("Send this turn's message again")
                .on_click(cx.listener(move |this, _, window, cx| send(this, &prompt, window, cx))),
        ),
        None => row,
    };
    div()
        .debug_selector(|| "interrupted-note".into())
        .child(row)
        .into_any_element()
}
