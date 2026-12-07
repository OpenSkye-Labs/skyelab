//! How a thread page looks. State and behavior live in `thread.rs`.

use super::thread::{CONTEXT, ThreadView};
use super::thread_find::FindHost as _;
use super::{NewThread, OpenSettings, OpenThread, SelectProject};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Button, Tooltip};
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
};

#[path = "thread_mode_picker.rs"]
pub(super) mod mode_picker;
#[path = "new_thread_hero.rs"]
mod new_thread_hero;
#[path = "subagent_strip.rs"]
pub(super) mod subagent_strip;

/// Agent text is untrusted (a repo can steer it), so its links only open web pages, never
/// `file://` paths or app URL schemes.
pub(super) fn opens_in_browser(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

impl ThreadView {
    /// The note above the composer when no agent runs (starting shows in its working row).
    pub(in crate::workspace) fn agent_note(&self, refused: bool) -> Option<&'static str> {
        if self.starting || self.thread.is_none() || self.session.is_some() || refused {
            None
        } else if self.read_only {
            Some("This thread has ended and has no agent session to continue. Start a new thread.")
        } else if self.items.is_empty() {
            None // nothing ran yet (a new side chat): there is no agent to have ended
        } else if super::thread::composer::new_session_pending(&self.items) {
            Some("Your next message starts a new session.")
        } else {
            Some("The agent has ended. Send a message to continue its session.")
        }
    }

    fn render_header(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let project = self.project_name.clone();
        let path = ui::short_path(&self.cwd, dirs::home_dir().as_deref());
        let floor = breadcrumb_floor(&project, window);
        // The window's top row: breadcrumb and account, then the dock toggles. The thread's folder, branch, git and
        // lineage controls are in the thread details card.
        super::layout::page_header(window, cx)
            .child(
                h_flex()
                    .id("thread-breadcrumb")
                    // Windows: the breadcrumb's empty space moves the window; its links occlude it (`thread_link`).
                    .map(ui::drag_area)
                    .flex_1()
                    // On a narrow center the title, then the folder, give way; the account chip never shrinks (#69).
                    .min_w(floor)
                    .overflow_hidden()
                    .gap_2()
                    .text_size(ui::BODY)
                    .font_weight(FontWeight::MEDIUM)
                    .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
                    .child(
                        div()
                            .debug_selector(|| "thread-header-project".into())
                            .min_w_0()
                            .truncate()
                            .text_color(theme.muted_foreground)
                            .child(project),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(theme.muted_foreground.opacity(0.6))
                            .child("/"),
                    )
                    .children(self.delegated_label().map(|label| {
                        h_flex()
                            .id("thread-header-delegated")
                            .test_support()
                            .debug_selector(|| "thread-header-delegated".into())
                            // Read out (agent-desktop, VoiceOver) like the breadcrumb's links around it.
                            .role(gpui::accesskit::Role::Label)
                            .aria_label(label.clone())
                            .flex_shrink_0()
                            .gap_2()
                            .text_color(theme.muted_foreground)
                            .child(label)
                            .child(div().opacity(0.6).child("/"))
                    }))
                    .children(self.parent.clone().map(|(id, title)| {
                        h_flex()
                            .flex_shrink_0()
                            .gap_2()
                            .child(thread_link("parent-link", id, title))
                            .child(
                                div()
                                    .text_color(theme.muted_foreground.opacity(0.6))
                                    .child("/"),
                            )
                    }))
                    // T3's breadcrumb: the title shrinks far faster than the folder, so it truncates first, down to 40 px;
                    // then a fork's source link gives way, then the folder.
                    .child(
                        div()
                            .debug_selector(|| "thread-header-title".into())
                            .flex_shrink(100.)
                            .min_w(px(40.))
                            .truncate()
                            .child(self.title()),
                    )
                    .children(self.composer.extras.forked_from.clone().map(|(id, label)| {
                        thread_link("forked-from", id, label)
                            .flex_shrink(8.)
                            .min_w(px(72.))
                    })),
            )
            .children(self.render_env_badge(cx))
            .child(super::layout::panel_toggles(window, cx, true))
            .into_any_element()
    }

    fn render_cta(&self, cx: &mut Context<Self>) -> AnyElement {
        banner(
            "This folder isn't bound to an account",
            format!(
                "SkyeLab never picks an account for you. Bind {} to one, then send again.",
                ui::short_path(&self.cwd, dirs::home_dir().as_deref())
            ),
            div().debug_selector(|| "bind-cta".into()).child(
                Button::new("bind-cta")
                    .primary()
                    .small()
                    .label("Bind this folder to an account")
                    .on_click(|_, window, cx| {
                        crate::workspace::dispatch(Box::new(OpenSettings), window, cx)
                    }),
            ),
            cx,
        )
    }
}

impl ThreadView {
    fn render_refused(&self, reason: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let project_id = self.project_id;
        banner(
            "This thread can't continue here",
            reason,
            h_flex().gap_2().children(self.handoff_cta(cx)).child(
                div().debug_selector(|| "new-thread-cta".into()).child(
                    Button::new("new-thread-cta")
                        .primary()
                        .small()
                        .label("Start a new thread")
                        .on_click(move |_, window, cx| {
                            // The sidebar may show another project by now; start in this thread's.
                            crate::workspace::dispatch(
                                Box::new(SelectProject { id: project_id }),
                                window,
                                cx,
                            );
                            crate::workspace::dispatch(Box::new(NewThread), window, cx);
                        }),
                ),
            ),
            cx,
        )
    }
}

/// The breadcrumb's floor on a narrow page (`docs/gpui/fitting.md`): the folder (up to 80 px, so the toggles fit a
/// 360 px page), the "/" and gaps, and 40 px of title. With a zero basis and no floor, the account chip kept its width
/// and the folder shrank to nothing.
fn breadcrumb_floor(project: &str, window: &Window) -> gpui::Pixels {
    let mut style = window.text_style();
    style.font_weight = FontWeight::MEDIUM;
    let size = ui::BODY.to_pixels(window.rem_size());
    let width = |text: &str| {
        window
            .text_system()
            .shape_line(
                text.to_owned().into(),
                size,
                &[style.to_run(text.len())],
                None,
            )
            .width
            + px(1.)
    };
    let gap = px(8.); // gap_2
    width(project).min(px(80.)) + gap + width("/") + gap + px(40.)
}

/// A warning banner over the composer (T3's composer banner): a tinted card with a title, why, and the next step.
fn banner(
    title: &'static str,
    detail: impl Into<SharedString>,
    action: impl IntoElement,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .max_w(ui::CHAT_MAX_W)
        .mb_2()
        .px_4()
        .py_3()
        .gap_1()
        .rounded(ui::RADIUS_LG)
        .bg(theme.warning.opacity(0.1))
        .border_1()
        .border_color(theme.warning.opacity(0.35))
        .child(
            div()
                .text_size(ui::BODY)
                .font_weight(FontWeight::MEDIUM)
                .child(title),
        )
        .child(
            div()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(detail.into()),
        )
        .child(div().pt_1().self_start().child(action))
        .into_any_element()
}

/// A button that opens thread `id`.
fn thread_link(element_id: impl Into<gpui::ElementId>, id: i64, title: SharedString) -> Button {
    Button::new(element_id)
        .ghost()
        .xsmall()
        .label(title)
        .map(ui::no_drag)
        .on_click(move |_, window, cx| {
            crate::workspace::dispatch(Box::new(OpenThread { id }), window, cx)
        })
}

impl Render for ThreadView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("ThreadView");
        let header = self.render_header(window, cx);
        let cta = self.needs_binding.then(|| self.render_cta(cx));
        let discard_confirm = self.render_discard_confirm(cx);
        let bypass_confirm = self.render_bypass_confirm(cx);
        let refused = self
            .resume_refused
            .clone()
            .map(|r| self.render_refused(r, cx));
        self.sync_dock_placeholder(window, cx);
        let dock = self.render_dock(window, cx);
        let limit = self.render_limit_banner(cx);
        let composer = self.render_composer(window, cx);
        let failure = self.render_failure(cx);
        let find = self.render_find(cx);
        let strip = self.render_subagent_strip(cx);
        let quote = self.render_quote_button(cx);
        let message_menu = self.render_message_menu(cx);
        let (stack_focus, ..) = self.timeline.entry.handles(cx);
        // The details card's lane (T3's chat canvas): the rows move over for an inline card.
        let card = !self.is_side_chat() && super::layout::docks(window, cx).details;
        let (widths, wid) = (
            self.details.page_width.clone(),
            window.window_handle().window_id(),
        );
        let width = widths.borrow().get(&wid).copied().unwrap_or_default();
        let lane = super::chat_lane::lane(width, card);
        let measure = super::chat_lane::measure(widths, wid, card, cx.entity_id());
        let timeline = self.quote_listeners(div(), cx);
        let theme = cx.theme();
        // T3's working row: how long the turn has run, ticking (`tick_while_working`).
        // A running hook (the account's own hooks) names itself instead, with a hint once it is slow, and a launch
        // that hasn't answered yet names its startup step.
        let (working, hook_hint) = match self.running_hook().filter(|_| self.turn_running()) {
            Some((line, hint)) => (Some(line), hint),
            None => (
                self.startup_line()
                    .filter(|_| (self.starting || self.turn_running()) && self.is_live())
                    .or_else(|| {
                        self.turn_started_ms
                            .filter(|_| self.turn_running() && !self.asks_user())
                            .map(|at| format!("Working for {}", ui::elapsed(ui::now_ms() - at)))
                    }),
                None,
            ),
        };
        let note = self.agent_note(refused.is_some());
        let body = if self.items.is_empty() && !self.read_only {
            let project = &self.project_name;
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .pb(super::floating_stack::height(
                    &self.details.stack_heights,
                    wid,
                ))
                .pl(super::chat_lane::PAD + lane.start)
                .pr(super::chat_lane::PAD + lane.end)
                .child(match self.thread.is_none() && !self.is_side_chat() {
                    true => self.render_new_thread_hero(cx),
                    false => {
                        let (title, hint) = self.empty_copy(project);
                        ui::EmptyState::new(title)
                            .hint(hint)
                            .page()
                            .into_any_element()
                    }
                })
                .into_any_element()
        } else {
            timeline
                .flex_1()
                .min_h_0()
                .pl(lane.start)
                .pr(lane.end)
                .relative()
                .flex()
                .flex_col()
                .children(quote)
                .children(find)
                .child(super::timeline_view::cached(&self.timeline_view, window))
                .into_any_element()
        };
        let line = |text: SharedString, color: gpui::Hsla| {
            div()
                .w_full()
                .max_w(ui::CHAT_MAX_W)
                .mb_2()
                .px_1()
                .text_size(ui::META)
                .text_color(color)
                .child(text)
        };
        let stack = v_flex()
            .w_full()
            .items_center()
            .children(cta)
            .children(discard_confirm)
            .children(bypass_confirm)
            .children(refused)
            .children((self.unsaved_events > 0).then(|| {
                line(
                    format!(
                        "{} events weren't saved (the store refused them). SkyeLab keeps retrying; \
                                 closing this tab or quitting before then loses them.",
                        self.unsaved_events
                    )
                    .into(),
                    ui::ink(theme, theme.warning),
                )
                .debug_selector(|| "unsaved-events".into())
            }))
            .children(failure)
            .children(
                self.error
                    .clone()
                    .map(|e| line(e, ui::ink(theme, theme.danger))),
            )
            .children(note.map(|n| line(n.into(), theme.muted_foreground)))
            .children(working.map(|w| {
                line(w.into(), theme.muted_foreground).debug_selector(|| "working-for".into())
            }))
            .children(hook_hint.map(|h| {
                line(h.into(), ui::ink(theme, theme.warning)).debug_selector(|| "slow-hook".into())
            }))
            .children(strip)
            .children(limit)
            .children(dock)
            .child(composer)
            // Tracked only to know the focus is in here (`timeline_entry`): a press never moves the focus to it.
            .track_focus(&stack_focus)
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .into_any_element();
        v_flex()
            .id("thread")
            // F6 lands here: a named region, as the sidebar's, so assistive tech says where (#218).
            .role(gpui::accesskit::Role::Group)
            .aria_label(if self.is_side_chat() {
                "Side chat"
            } else {
                "Conversation"
            })
            .key_context(CONTEXT)
            .test_support()
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::tab_prev_into_timeline))
            .on_action(cx.listener(Self::send_prompt))
            .on_action(cx.listener(Self::send_queued_key))
            .on_action(cx.listener(Self::attach_files))
            .on_action(cx.listener(Self::stash_prompt))
            .on_action(cx.listener(Self::toggle_dictation))
            .on_action(cx.listener(Self::cancel_dictation))
            .on_action(cx.listener(Self::history_up))
            .on_action(cx.listener(Self::history_down))
            .on_action(cx.listener(Self::menu_up))
            .on_action(cx.listener(Self::menu_down))
            .on_action(cx.listener(Self::menu_accept))
            .on_action(cx.listener(Self::menu_close))
            .on_action(cx.listener(Self::picker_up))
            .on_action(cx.listener(Self::picker_down))
            .on_action(cx.listener(Self::picker_accept))
            .on_action(cx.listener(Self::picker_close))
            .on_action(cx.listener(Self::picker_jump))
            .on_action(cx.listener(Self::interrupt))
            .on_action(cx.listener(Self::stop))
            .map(|el| self.handoff_actions(el, cx))
            .when(self.dock_step().is_some(), |v| {
                v.on_action(cx.listener(Self::focus_question))
            })
            // This machine's worktree, Changes, side chats, scheduling and restart: never offered on another
            // machine's thread (R6 brings that machine's own).
            .when(self.remote.is_none(), |v| {
                v.on_action(cx.listener(Self::schedule_prompt))
                    .on_action(cx.listener(Self::restart_session))
                    .on_action(cx.listener(Self::toggle_worktree))
                    .on_action(cx.listener(Self::open_changes))
                    .on_action(cx.listener(Self::open_worktree_terminal))
                    .on_action(cx.listener(Self::discard_worktree))
                    .on_action(cx.listener(Self::confirm_discard))
                    .on_action(cx.listener(Self::cancel_discard))
            })
            // Another machine's own Changes and checkout pick, when it speaks 1.12.
            .when(self.remote.is_some() && self.remote_speaks_git(cx), |v| {
                v.on_action(cx.listener(Self::toggle_worktree))
                    .on_action(cx.listener(Self::open_changes))
            })
            .on_action(cx.listener(Self::find_in_thread))
            .when(!self.is_side_chat() && self.remote.is_none(), |v| {
                v.on_action(cx.listener(Self::new_side_chat))
            })
            .on_action(cx.listener(Self::find_next))
            .on_action(cx.listener(Self::find_previous))
            .on_action(cx.listener(Self::close_find))
            .size_full()
            .bg(theme.background)
            .when(!self.is_side_chat(), |v| v.child(header)) // its pane has its own
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .flex()
                    .flex_col()
                    .child(body)
                    .child(super::floating_stack::float(
                        stack,
                        (lane.start, lane.end, super::chat_lane::PAD),
                        (self.details.stack_heights.clone(), wid, cx.entity_id()),
                        cx,
                    )),
            )
            .children(message_menu)
            .child(measure)
    }
}
