//! A subagent's own timeline in a right-panel tab (T3's subagent tab, docs/user/subagents.md): what it was asked, the
//! calls it made and its report, live while it runs. Read-only: provider subagents take no messages. One tab, reused
//! for the card clicked last; it leaves the dock when another thread shows.

use super::Workspace;
use super::center::Page;
use super::subagent::{SubagentItem, SubagentStatus, card};
use super::thread::ThreadView;
use super::thread_model::Item;
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::dock::{Panel, PanelId};
use crate::ui::{h_flex, v_flex};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, FontWeight, SharedString,
    Subscription, WeakEntity, Window, div, prelude::*,
};
use skyelab_core::hidden_text::reveal;

pub struct SubagentPanel {
    parent: WeakEntity<ThreadView>,
    /// The parent thread's row, to leave the dock when another thread shows.
    pub(super) parent_id: Option<i64>,
    /// The subagent card's id (its Agent call's).
    pub(super) id: String,
    focus: FocusHandle,
    /// Draws again as the parent's items change (the subagent's calls stream into them).
    _observe: Option<Subscription>,
}

impl SubagentPanel {
    fn show(&mut self, parent: &Entity<ThreadView>, id: String, cx: &mut Context<Self>) {
        self.parent = parent.downgrade();
        // A side chat's tab goes with the thread it is the side chat of.
        let row = parent.read(cx).thread.as_ref();
        self.parent_id = row.map(|t| t.side_of.unwrap_or(t.id));
        self.id = id;
        self._observe = Some(cx.observe(parent, |_, _, cx| cx.notify()));
        cx.notify();
    }

    fn find<'a>(&self, v: &'a ThreadView) -> Option<&'a SubagentItem> {
        v.items.iter().rev().find_map(|i| match i {
            Item::Subagent(s) if s.id == self.id => Some(s),
            _ => None,
        })
    }

    /// The card as the timeline shows it: a running one whose agent is gone reads Stopped, as on the card.
    fn item(&self, cx: &App) -> Option<SubagentItem> {
        use super::thread_items::ItemsView as _;
        let parent = self.parent.upgrade()?;
        let v = parent.read(cx);
        let mut s = self.find(v)?.clone();
        if s.status == SubagentStatus::Running && !v.agent_alive() {
            s.status = SubagentStatus::Stopped;
        }
        Some(s)
    }
}

impl crate::ui::dock::BasePanel for SubagentPanel {
    fn panel_name(&self) -> &'static str {
        "Subagent"
    }
    fn closable(&self, _: &App) -> bool {
        true
    }
    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for SubagentPanel {
    fn tab_name(&self, cx: &App) -> Option<SharedString> {
        let parent = self.parent.upgrade();
        let kind = parent
            .as_ref()
            .and_then(|p| self.find(p.read(cx)))
            .map(|s| reveal(&s.kind).into_owned());
        Some(format!("Subagent · {}", kind.unwrap_or_default()).into())
    }
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.tab_name(cx).unwrap_or_default();
        let inner =
            crate::workspace::shown_text::label(format!("subagent-tab {title}"), title.clone())
                .id("subagent-tab-title")
                .tooltip(crate::ui::Tooltip::text(title));
        crate::workspace::tab_context_menu::tab_title(cx.entity_id().into(), inner)
    }
    fn zoom_control(&self, _: &App) -> Option<crate::ui::dock::PanelControl> {
        None
    }
}

impl Focusable for SubagentPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SubagentPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("SubagentPanel");
        let item = self.item(cx);
        let root = self
            .parent
            .upgrade()
            .filter(|p| p.read(cx).remote.is_none())
            .map(|p| p.read(cx).cwd.clone());
        let theme = cx.theme();
        let body = match &item {
            None => vec![
                div()
                    .text_size(ui::BODY)
                    .text_color(theme.muted_foreground)
                    .child("This subagent is no longer in the thread."),
            ],
            Some(s) => {
                let status = match s.status {
                    SubagentStatus::Running => ui::ink(theme, theme.info),
                    SubagentStatus::Failed => ui::ink(theme, theme.danger),
                    _ => theme.muted_foreground,
                };
                let head = v_flex()
                    .gap_1()
                    .pb_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .gap_2()
                            .text_size(ui::BODY)
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(reveal(&s.kind).into_owned()),
                            )
                            .child(
                                div()
                                    .text_size(ui::META)
                                    .text_color(status)
                                    .child(card::status_text(s)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(reveal(&s.description).into_owned()),
                    );
                let activity = (s.status == SubagentStatus::Running)
                    .then(|| s.activity.as_deref().map(|a| reveal(a).into_owned()))
                    .flatten()
                    .map(|a| {
                        div()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(a)
                    });
                let mut rows = vec![head];
                rows.extend(card::calls(s, root.as_deref(), cx));
                rows.extend(activity);
                rows.extend(card::report(s, cx));
                rows
            }
        };
        v_flex()
            .id("subagent-panel")
            .debug_selector(|| "subagent-panel".into())
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.theme().background)
            .p_3()
            .gap_1()
            .overflow_y_scroll()
            .a11y_scroll_area()
            .children(body)
    }
}

impl Workspace {
    /// Shows subagent card `id` of `parent` in the right dock's subagent tab, made once and reused.
    pub(super) fn open_subagent(
        &mut self,
        parent: &Entity<ThreadView>,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let panel = match &self.subagent_panel {
            Some(p) => p.clone(),
            None => {
                let panel = cx.new(|cx| SubagentPanel {
                    parent: WeakEntity::new_invalid(),
                    parent_id: None,
                    id: String::new(),
                    focus: cx.focus_handle(),
                    _observe: None,
                });
                self.subagent_panel = Some(panel.clone());
                panel
            }
        };
        panel.update(cx, |p, cx| p.show(parent, id.to_owned(), cx));
        let pid: PanelId = panel.entity_id().into();
        if self.dock.read(cx).panel(pid).is_none() {
            self.add_right_panel(panel, window, cx);
        }
        self.show_right_panel(pid, window, cx);
    }

    /// Another thread shows: the subagent tab of the one left goes (its card opens it again).
    pub(super) fn sync_subagent_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.subagent_panel.clone() else {
            return;
        };
        // As side chats do: pages with no thread (Welcome, Pull requests) leave the tab as it is.
        let shown = match &self.page {
            Page::Thread(_) => self
                .current_thread()
                .and_then(|v| v.read(cx).thread.as_ref().map(|t| t.id)),
            Page::RemoteThread(_) | Page::Compare(_) => None,
            _ => return,
        };
        let pid: PanelId = panel.entity_id().into();
        if panel.read(cx).parent_id != shown && self.dock.read(cx).panel(pid).is_some() {
            self.dock
                .update(cx, |dock, cx| dock.remove_panel(panel, window, cx));
        }
    }
}
