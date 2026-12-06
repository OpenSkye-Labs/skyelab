//! Providers' account list (T3's `ProviderInstanceCard` rows): the provider tile with the account's color dot, the
//! name and one status line, a dot before it only when the account needs attention. The list is one roving Tab
//! stop (docs/gpui/keyboard.md, "Focus model"): Tab enters on the selected row, Up and Down move the selection,
//! Return or Right goes to the detail's Log in.

use super::*;
use crate::ui::TestSupportExt as _;
use crate::workspace::login_status::Status;
use gpui::{AnyElement, KeyBinding, actions};

actions!(providers, [NextAccount, PrevAccount, OpenAccount]);

const LIST_CONTEXT: &str = "ProvidersList";

pub(in crate::settings) fn bind_keys(cx: &mut App) {
    let list = Some(LIST_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("down", NextAccount, list),
        KeyBinding::new("up", PrevAccount, list),
        KeyBinding::new("enter", OpenAccount, list),
        KeyBinding::new("right", OpenAccount, list),
    ]);
}

/// The dot a row shows before its status: only for an account that needs attention.
fn alert(status: Option<&Status>, theme: &ui::Theme) -> Option<gpui::Hsla> {
    match status? {
        Status::SignedOut | Status::NotFound(..) => Some(theme.warning),
        Status::Unknown(_) => Some(theme.danger),
        Status::SignedIn(_) | Status::Checking => None,
    }
}

impl Settings {
    /// Keeps one focus handle per account, so a row keeps its focus across redraws and reloads.
    pub(in crate::settings) fn sync_rows(&mut self, cx: &App) {
        let rows = &mut self.providers.rows;
        rows.retain(|id, _| self.config.accounts.iter().any(|a| &a.id == id));
        for a in &self.config.accounts {
            rows.entry(a.id.clone())
                .or_insert_with(|| cx.focus_handle());
        }
    }

    fn move_selection(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let accounts = &self.config.accounts;
        let Some(at) = self
            .selected_account_id()
            .and_then(|id| accounts.iter().position(|a| a.id == id))
        else {
            return;
        };
        let to = at
            .saturating_add_signed(by)
            .min(accounts.len().saturating_sub(1));
        let id = accounts[to].id.clone();
        self.select_account(&id, window, cx);
        if let Some(h) = self.providers.rows.get(&id) {
            window.focus(h, cx);
        }
    }

    fn next_account(&mut self, _: &NextAccount, window: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, window, cx);
    }

    fn prev_account(&mut self, _: &PrevAccount, window: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, window, cx);
    }

    fn open_account(&mut self, _: &OpenAccount, window: &mut Window, cx: &mut Context<Self>) {
        // While the account is being edited its pane is the form, which has no Log in.
        if self.editing.is_some() && self.editing == self.selected_account_id() {
            self.label_input.update(cx, |s, cx| s.focus(window, cx));
        } else {
            window.focus(&self.providers.login_focus, cx);
        }
    }

    pub(super) fn render_list(
        &self,
        side: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.selected_account_id();
        let rows: Vec<AnyElement> = self
            .config
            .accounts
            .iter()
            .map(|a| self.render_row(a, selected.as_deref() == Some(a.id.as_str()), window, cx))
            .collect();
        let theme = cx.theme();
        // The Add row sits outside the list's keys: Return on it opens the dialog, not the selected account's Log in.
        let list = v_flex()
            .id("providers-list-rows")
            .role(gpui::accesskit::Role::List)
            .aria_label("Provider accounts")
            .key_context(LIST_CONTEXT)
            .on_action(cx.listener(Self::next_account))
            .on_action(cx.listener(Self::prev_account))
            .on_action(cx.listener(Self::open_account))
            .children(rows);
        v_flex()
            .id("providers-list")
            .debug_selector(|| "providers-list".into())
            .flex_shrink_0()
            .border_color(theme.border)
            .map(|d| {
                if side {
                    d.w(px(LIST_W)).border_r_1()
                } else {
                    d.w_full().border_b_1()
                }
            })
            .child(list)
            .child(self.render_add_row(cx))
            .into_any_element()
    }

    fn render_row(
        &self,
        a: &Account,
        on: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let status = self.login.read(cx).get(a);
        let (words, color, why) = Status::label(status, theme);
        let dot = alert(status, theme);
        let id = a.id.clone();
        let row_id = format!("providers-row-{}", a.id);
        let sel_name = format!("providers-row-name-{}", a.id);
        let (sel_row, sel_dot, sel_alert, sel_status) = (
            row_id.clone(),
            format!("providers-row-dot-{}", a.id),
            format!("providers-row-alert-{}", a.id),
            format!("login-status-{}", a.id),
        );
        let row = ui::row_surface(h_flex(), SharedString::from(row_id), on, theme)
            .debug_selector(move || sel_row)
            .aria_label(a.label.clone())
            .aria_description(words.clone())
            .rounded(px(0.))
            .border_0()
            .border_b_1()
            .border_color(theme.border.opacity(0.5))
            .min_h(px(64.))
            .px_4()
            .py_3()
            .gap_3()
            .child(div().debug_selector(move || sel_dot).child(provider_mark(
                a.provider,
                ui::account_color_in(cx, &a.id),
                cx,
            )))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .debug_selector(move || sel_name)
                            .truncate()
                            .text_size(ui::BODY)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(a.label.clone()),
                    )
                    .child(
                        h_flex()
                            .min_w_0()
                            .gap_1p5()
                            .text_size(ui::META)
                            .children(dot.map(|c| {
                                div()
                                    .debug_selector(move || sel_alert)
                                    .child(ui::StatusDot::new(c))
                            }))
                            .child(
                                div()
                                    .id(SharedString::from(sel_status.clone()))
                                    .debug_selector(move || sel_status)
                                    .min_w_0()
                                    .truncate()
                                    .text_color(color)
                                    .child(words)
                                    .when_some(why, |d, why| d.tooltip(ui::Tooltip::text(why))),
                            ),
                    ),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.select_account(&id, window, cx)));
        let focus = self
            .providers
            .rows
            .get(&a.id)
            .map(|h| h.clone().tab_stop(on));
        let focused = focus.as_ref().is_some_and(|h| h.is_focused(window));
        let ring = theme.ring;
        let row = ui::keyboard_ring::ring(row, focused, window, move |r| {
            r.border_1().border_color(ring)
        });
        match focus {
            Some(h) => ui::focus_scroll::track_focused(focused, row.test_support().track_focus(&h))
                .into_any_element(),
            None => row.test_support().into_any_element(),
        }
    }

    /// The list's last row (T3's "+ Add provider"): opens the add dialog.
    fn render_add_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let (hover, ring) = (theme.sidebar_accent.opacity(0.7), theme.ring);
        ui::Pressable::new("providers-add-row")
            .debug_selector(|| "providers-add-row".into())
            .role(gpui::accesskit::Role::Button)
            .accessibility_label("Add account")
            .justify_start()
            .min_h(px(44.))
            .px_4()
            .gap_3()
            .border_1()
            .border_color(gpui::transparent_black())
            .text_size(ui::BODY)
            .text_color(muted)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .keyboard_ring(move |s| s.border_color(ring))
            .child(ui::Icon::new(SkyeIcon::Plus).size_4())
            .child("Add account")
            .on_click(cx.listener(|this, _, window, cx| this.open_add_dialog(window, cx)))
            .into_any_element()
    }
}
