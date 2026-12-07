//! Settings → Chat's composer menus: when Enter sends, what a message sent mid-turn does, and live Markdown.

use super::Settings;
use gpui::{AnyElement, Context};
use skyelab_core::{FollowUp, SendShortcut};
use std::rc::Rc;

impl Settings {
    /// Settings → Chat's send shortcut menu (T3's three choices).
    pub(super) fn send_shortcut_choice(&self, now: SendShortcut, cx: &Context<Self>) -> AnyElement {
        let m = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl"
        };
        let choices = [
            (SendShortcut::Enter, "Enter".to_owned()),
            (
                SendShortcut::ModEnterMultiline,
                format!("{m} + Enter for multiline prompts"),
            ),
            (SendShortcut::ModEnter, format!("{m} + Enter always")),
        ];
        let key = |v: SendShortcut| Some(format!("{v:?}"));
        let label = choices
            .iter()
            .find(|(v, _)| *v == now)
            .map(|(_, l)| l.clone())
            .unwrap_or_default();
        let options = choices.iter().map(|(v, l)| (key(*v), l.clone())).collect();
        let pick: super::project_scope::Pick = Rc::new(move |this, picked, cx| {
            if let Some((v, _)) = choices.iter().find(|(v, _)| key(*v) == picked) {
                let v = *v;
                this.set_threads(move |t| t.send_shortcut = v, cx);
            }
        });
        let shown = ("Send shortcut", label);
        self.dropdown("chat-send-shortcut", shown, key(now), options, pick, cx)
    }

    /// Settings → Chat's follow-up behavior menu (T3's Queue or Steer).
    pub(super) fn follow_up_choice(&self, now: FollowUp, cx: &Context<Self>) -> AnyElement {
        let choices = [(FollowUp::Queue, "Queue"), (FollowUp::Steer, "Steer")];
        let key = |v: FollowUp| Some(format!("{v:?}"));
        let label = choices
            .iter()
            .find(|(v, _)| *v == now)
            .map_or("", |(_, l)| l);
        let options = choices
            .iter()
            .map(|(v, l)| (key(*v), (*l).to_owned()))
            .collect();
        let pick: super::project_scope::Pick = Rc::new(move |this, picked, cx| {
            if let Some((v, _)) = choices.iter().find(|(v, _)| key(*v) == picked) {
                let v = *v;
                this.set_threads(move |t| t.follow_up = v, cx);
            }
        });
        let shown = ("Follow-up behavior", label.to_owned());
        self.dropdown("chat-follow-up", shown, key(now), options, pick, cx)
    }

    /// Settings → Chat's rich text switch (T3's "Rich text composer").
    pub(super) fn rich_text_setting(&self, on: bool, cx: &mut Context<Self>) -> AnyElement {
        super::widgets::setting(
            true,
            "Rich text composer",
            "Styles Markdown as you type and shows its raw markers where the caret is; the agent gets exactly the \
             Markdown typed. Shift+Enter continues a list, Tab and Shift+Tab indent it, and Enter in a code block \
             keeps its indent.",
            crate::ui::Switch::new("chat-rich-text")
                .checked(on)
                .accessibility_label("Rich text composer")
                .on_click(cx.listener(|this, on: &bool, _, cx| {
                    let on = *on;
                    this.set_threads(move |t| t.rich_text_composer = on, cx)
                })),
            cx,
        )
    }
}
