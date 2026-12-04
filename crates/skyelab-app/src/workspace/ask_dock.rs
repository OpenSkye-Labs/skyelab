//! A pending question or permission ask docked on top of the composer, after T3's ComposerPendingUserInputPanel: it
//! never scrolls away with the timeline. A question shows one at a time with numbered options; the composer's text is
//! that question's own answer, and Send reads Next, then Submit. A plan stays a card in the timeline, as in T3.

use super::ask_cards::{self, OTHER, questions};
use super::question_drafts;
use super::thread::ThreadView;
use super::thread_model::ApprovalItem;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::{self, Kbd, SkyeIcon, icon_button};
use crate::ui::{h_flex, v_flex};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use skyelab_agent::Decision;

const ANSWER_HINT: &str = "Type your own answer, or leave this blank to use the selected option";
pub(in crate::workspace) const PICK_HINT: &str = "Pick an option above, or type your own answer";
const DIGITS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
/// How far the composer covers the question panel's bottom edge.
const OVERLAP: gpui::Pixels = px(18.);
const DECLINE_HINT: &str = "Send a message to decline and redirect the agent";

#[path = "ask_dock_keys.rs"]
mod keys;
pub(in crate::workspace) use keys::{FOCUS_QUESTION_KEY, FocusQuestion};
#[path = "ask_dock_send.rs"]
mod send;
#[cfg(all(test, unix))] // its test drives the fake agent, a shell script
pub(super) use send::next_label;

impl ThreadView {
    /// The newest unanswered question or permission ask while the agent can take an answer.
    pub(in crate::workspace) fn dock(&self) -> Option<&ApprovalItem> {
        self.session.as_ref()?;
        self.items.iter().rev().find_map(|i| match i {
            // A question that doesn't parse stays a card in the timeline, where Skip still works.
            super::thread_model::Item::Approval(a)
                if a.decision.is_none()
                    && a.tool != skyelab_agent::PLAN_TOOL
                    && (a.tool != skyelab_agent::QUESTION_TOOL
                        || !questions(&a.raw).is_empty()) =>
            {
                Some(a)
            }
            _ => None,
        })
    }

    /// The docked question's (step, count), when the dock holds a question.
    pub(in crate::workspace) fn dock_step(&self) -> Option<(usize, usize)> {
        let a = self
            .dock()
            .filter(|a| a.tool == skyelab_agent::QUESTION_TOOL)?;
        let n = questions(&a.raw).len().max(1);
        let step = self.drafts.get(&a.id).map_or(0, |d| d.step);
        Some((step.min(n - 1), n))
    }

    /// The composer's placeholder with no question docked: a side chat's is short, since the tools panel's lane cut
    /// the full one mid-phrase (#188); a remote thread's names no menu.
    pub(in crate::workspace) fn idle_placeholder(&self) -> &'static str {
        if self.remote.is_some() {
            super::thread::remote_link::REMOTE_PLACEHOLDER // no `@` `$` `/` `#` menus there
        } else if self.is_side_chat() {
            "Ask anything"
        } else {
            super::thread::PLACEHOLDER
        }
    }

    /// The composer's placeholder follows the dock (a side chat's idle one is short); set only when it changes, so a
    /// render never redraws itself.
    pub(in crate::workspace) fn sync_dock_placeholder(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let want = match self.dock() {
            Some(a) if a.tool == skyelab_agent::QUESTION_TOOL => {
                let picked = self.dock_step().is_some_and(|(step, _)| {
                    self.drafts
                        .get(&a.id)
                        .and_then(|d| d.picked.get(step))
                        .is_some_and(|p| p.iter().any(|&o| o != OTHER))
                });
                Some(if picked { ANSWER_HINT } else { PICK_HINT })
            }
            Some(_) => Some(DECLINE_HINT),
            None => None,
        };
        // Answers sent and the question gone: the composer, which held the last answer, empties.
        let docked = self.dock().map(|a| a.id.clone());
        if self.composer.dock_sent.is_some() && self.composer.dock_sent != docked {
            self.composer.dock_sent = None;
            self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        }
        self.focus_new_question(window, cx);
        let text = want.unwrap_or(self.idle_placeholder());
        if Some(text) == self.composer.dock_placeholder {
            return;
        }
        self.composer.dock_placeholder = Some(text);
        self.prompt
            .update(cx, |p, cx| p.set_placeholder(text, window, cx));
    }

    /// Next (or Submit on the last question): the composer's text becomes this question's answer, else its picks do.
    pub(in crate::workspace) fn advance_question(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((step, n)) = self.dock_step() else {
            return;
        };
        let Some(id) = self.dock().map(|a| a.id.clone()) else {
            return;
        };
        // Sent already and waiting on the agent: a second Submit would send again (an error lets it retry).
        if self.composer.dock_sent.as_deref() == Some(id.as_str()) && self.error.is_none() {
            return;
        }
        let text = self.prompt.read(cx).value().to_string();
        question_drafts::type_answer(&self.items, &mut self.drafts, &id, step, &text);
        if !self.step_answered(&id, step) {
            self.composer.notice = Some("Pick an option, or type your answer.".into());
            return cx.notify();
        }
        self.composer.notice = None;
        if step + 1 < n {
            question_drafts::set_step(&self.items, &mut self.drafts, &id, step + 1);
            let next = self
                .drafts
                .get(&id)
                .and_then(|d| d.typed.get(step + 1).cloned())
                .unwrap_or_default();
            self.prompt
                .update(cx, |p, cx| p.set_value(next, window, cx));
            cx.notify();
        } else {
            // The composer keeps the answer until the question is gone (`sync_dock_placeholder`), so a refused send
            // can be tried again.
            self.composer.dock_sent = Some(id.clone());
            self.submit_answers(&id, cx);
        }
    }

    /// Whether the docked question's `step` has an answer: typed text, a pick or a file.
    fn step_answered(&self, id: &str, step: usize) -> bool {
        self.drafts.get(id).is_some_and(|d| {
            d.typed.get(step).is_some_and(|t| !t.is_empty())
                || d.picked
                    .get(step)
                    .is_some_and(|p| p.iter().any(|&o| o != OTHER))
                || d.files.get(step).is_some_and(|f| !f.is_empty())
        })
    }

    /// Picks option `option` of the docked question; one pick moves on to the next question (never submits).
    fn dock_pick(&mut self, option: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some((step, n)), Some(a)) = (self.dock_step(), self.dock().cloned()) else {
            return;
        };
        let Some(q) = questions(&a.raw).into_iter().nth(step) else {
            return;
        };
        if option >= q.options.len() {
            return;
        }
        let on = self
            .drafts
            .get(&a.id)
            .and_then(|d| d.picked.get(step))
            .is_some_and(|p| p.contains(&option));
        if q.multi || !on {
            self.pick(&a.id, step, option, q.multi, cx);
        }
        if !q.multi && step + 1 < n {
            question_drafts::type_answer(&self.items, &mut self.drafts, &a.id, step, "");
            question_drafts::set_step(&self.items, &mut self.drafts, &a.id, step + 1);
            self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
            self.composer.dock_advanced = Some(std::time::Instant::now());
        }
        cx.notify();
    }

    /// The panel on the composer's top edge, or `None` with nothing to answer.
    pub(in crate::workspace) fn render_dock(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let a = self.dock()?.clone();
        let question = a.tool == skyelab_agent::QUESTION_TOOL;
        let body = if question {
            self.render_question_dock(&a, window, cx)
        } else {
            ask_cards::render_approval(self, &a, true, window, cx)
        };
        // A new ask settles in once, as new timeline rows do (none under Reduce Motion).
        let id = SharedString::from(format!("dock-ask-{}", super::ask_detail::ask_key(&a)));
        let body = crate::ui::motion::appear_row(body, id);
        // A question's panel runs under the composer's top edge, so the two read as one piece (T3's top drawer); an
        // approval card keeps its buttons clear of it.
        Some(
            div()
                .w_full()
                .max_w(ui::CHAT_MAX_W)
                .map(|d| if question { d.mb(-OVERLAP) } else { d.mb_2() })
                .debug_selector(|| "ask-dock".into())
                .child(body)
                .into_any_element(),
        )
    }

    fn render_question_dock(
        &mut self,
        a: &ApprovalItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The options scroll past a quarter of the window, so the chat above keeps its room (a plan's Approve).
        let options_h = (window.viewport_size().height * 0.25).clamp(px(96.), px(320.));
        let qs = super::ask_cards::shown_questions(&a.raw);
        let (step, n) = self.dock_step().unwrap_or((0, 1));
        let Some(q) = qs.get(step) else {
            return div().into_any_element();
        };
        let picked = self
            .drafts
            .get(&a.id)
            .and_then(|d| d.picked.get(step).cloned())
            .unwrap_or_default();
        let collapsed = self.composer.dock_collapsed.as_deref() == Some(a.id.as_str());
        let typing = !self.prompt.read(cx).value().trim().is_empty();
        let files = self
            .drafts
            .get(&a.id)
            .and_then(|d| d.files.get(step).cloned())
            .unwrap_or_default();
        // T3's compact panel: Attach sits in the header; the row of chips shows only once there are files.
        let attach = (!files.is_empty())
            .then(|| super::ask_files::answer_files(&a.id, step, &files, cx).into_any_element());
        let attach_id = a.id.clone();
        let theme = cx.theme();
        let id = a.id.clone();
        let fold_id = a.id.clone();
        let header = h_flex()
            .id("ask-dock-header")
            .role(gpui::accesskit::Role::Button)
            .aria_label(format!("{}: {}", q.header, q.question))
            .aria_expanded(!collapsed)
            .gap_1()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                let c = &mut this.composer.dock_collapsed;
                *c = if c.as_deref() == Some(fold_id.as_str()) {
                    None
                } else {
                    Some(fold_id.clone())
                };
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(if collapsed {
                        format!("{} · {}", q.header, q.question)
                    } else {
                        q.header.clone()
                    }),
            )
            .when(n > 1, |d| {
                d.child(
                    div()
                        .text_size(ui::META)
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("{}/{n}", step + 1)),
                )
            })
            .child(
                crate::ui::Icon::new(if collapsed {
                    SkyeIcon::ChevronUp
                } else {
                    SkyeIcon::ChevronDown
                })
                .size_3p5()
                .text_color(theme.muted_foreground),
            )
            .child(
                div()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .debug_selector(|| "question-attach".into())
                    .child(
                        icon_button(
                            SharedString::from(format!("attach-{id}")),
                            SkyeIcon::Paperclip,
                        )
                        .xsmall()
                        .tooltip("Attach files")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.attach_answer_files(&attach_id, step, cx)
                        })),
                    ),
            )
            .child(
                div()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        icon_button(SharedString::from(format!("skip-{id}")), SkyeIcon::Close)
                            .xsmall()
                            .tooltip("Skip the question")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.answer(&id, Decision::Deny, cx)
                            })),
                    ),
            );
        let mut rows = Vec::new();
        for (oi, (label, description)) in q.options.iter().enumerate() {
            let on = !typing && picked.contains(&oi);
            let key = DIGITS.get(oi).and_then(|d| gpui::Keystroke::parse(d).ok());
            rows.push(
                h_flex()
                    .id(SharedString::from(format!("dock-opt-{step}-{oi}")))
                    .role(if q.multi {
                        gpui::accesskit::Role::CheckBox
                    } else {
                        gpui::accesskit::Role::RadioButton
                    })
                    .aria_label(if description.is_empty() {
                        label.clone()
                    } else {
                        format!("{label}, {description}")
                    })
                    .aria_toggled(on.into())
                    .debug_selector(move || format!("dock-option-{oi}"))
                    .items_start()
                    .gap_2p5()
                    .py_1()
                    .px_1p5()
                    .rounded(ui::RADIUS_MD)
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.accent))
                    .text_color(if on {
                        theme.foreground
                    } else {
                        theme.foreground.opacity(0.7)
                    })
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.dock_pick(oi, window, cx)),
                    )
                    .child(
                        div()
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .child(option_mark(on, q.multi, theme)),
                    )
                    // One line per option: the description follows the label, muted, and gives way first.
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .h(px(20.))
                            .gap_2()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .max_w(gpui::relative(0.7))
                                    .truncate()
                                    .text_size(ui::BODY)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(label.clone()),
                            )
                            .when(!description.is_empty(), |d| {
                                d.child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(ui::META)
                                        .text_color(theme.muted_foreground)
                                        .child(description.clone()),
                                )
                            }),
                    )
                    .children(
                        key.map(|k| div().h(px(20.)).flex().items_center().child(Kbd::new(k))),
                    ),
            );
        }
        let focus = self
            .composer
            .dock_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        v_flex()
            .debug_selector(|| "question-dock".into())
            .track_focus(&focus)
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                focus.focus(window, cx)
            })
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, window, cx| {
                let k = &e.keystroke;
                if !k.modifiers.modified() && this.dock_key(&k.key, window, cx) {
                    cx.stop_propagation();
                } else if let Some(text) = k.key_char.as_deref().filter(|t| {
                    let m = &k.modifiers;
                    !(m.control || m.alt || m.platform || m.function)
                        && t.chars().all(|c| !c.is_control())
                }) {
                    this.dock_type(text, window, cx);
                    cx.stop_propagation();
                }
            }))
            .w_full()
            .gap_1()
            .px_4()
            .pt_2()
            .pb(px(12.) + OVERLAP)
            .rounded_t(ui::RADIUS_XL)
            .border_1()
            .border_color(theme.border)
            .bg(theme.muted)
            .child(header)
            .when(!collapsed, |d| {
                d.child(
                    div()
                        .pt_0p5()
                        .text_size(ui::BODY)
                        .text_color(theme.foreground.opacity(0.85))
                        .child(q.question.clone()),
                )
                .child(
                    v_flex()
                        .id("ask-dock-options")
                        .max_h(options_h)
                        .overflow_y_scroll()
                        .a11y_scroll_area()
                        .children(rows),
                )
                .children(attach)
            })
            .into_any_element()
    }
}

/// An option's radio (one pick) or checkbox (any).
pub(super) fn option_mark(on: bool, multi: bool, theme: &crate::ui::Theme) -> gpui::Div {
    let base = div()
        .size(px(14.))
        .flex_shrink_0()
        .border_1()
        .border_color(theme.foreground.opacity(0.55))
        .flex()
        .items_center()
        .justify_center();
    if multi {
        base.rounded(ui::RADIUS_SM).when(on, |d| {
            d.bg(theme.primary).border_color(theme.primary).child(
                crate::ui::Icon::new(SkyeIcon::Check)
                    .size_3()
                    .text_color(theme.primary_foreground),
            )
        })
    } else {
        base.rounded_full().when(on, |d| {
            d.bg(theme.primary).border_color(theme.primary).child(
                div()
                    .size(px(6.))
                    .rounded_full()
                    .bg(theme.primary_foreground),
            )
        })
    }
}
