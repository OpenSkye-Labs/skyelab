//! Settings → Providers (T3's Providers page, `ProviderSettingsPanel.tsx`): one card with the accounts listed on the
//! left and the selected account's detail on the right, stacked when narrow, and "Add provider account" as a dialog
//! in steps. Every account rule stays in `skyelab_core::AccountsConfig`; this is only how the page shows them.

use super::widgets::heading;
use super::*;
use crate::ui;
use crate::ui::SkyeIcon;
use crate::ui::{h_flex, v_flex};
use gpui::px;

mod add;
mod detail;
mod list;
pub(crate) use add::AddStep;
#[cfg(test)]
pub(super) use detail::login_variant;
pub(super) use list::bind_keys;

/// The list column's width side by side (T3's `17rem`).
const LIST_W: f32 = 272.;
/// The narrowest detail column that sits beside the list; any narrower and the panes stack.
const DETAIL_MIN_W: f32 = 360.;

/// The page's own state, kept apart from the form inputs it shares with editing.
pub(crate) struct ProvidersState {
    /// The account the detail pane shows; `None` (or a removed id) follows the first account.
    pub(super) selected: Option<String>,
    /// The open add dialog's step.
    pub(super) add_step: Option<AddStep>,
    /// Why Next can't go on from the dialog's Account step.
    pub(super) add_error: Option<String>,
    /// Each row's focus handle by account id; only the selected row is a Tab stop.
    pub(super) rows: HashMap<String, FocusHandle>,
    /// The detail's Log in: Return on a row goes there.
    pub(super) login_focus: FocusHandle,
    /// The heading's +: the add dialog's opener when the focus was elsewhere.
    pub(super) add_focus: FocusHandle,
}

impl ProvidersState {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            selected: None,
            add_step: None,
            add_error: None,
            rows: HashMap::new(),
            login_focus: cx.focus_handle(),
            add_focus: cx.focus_handle(),
        }
    }
}

impl Settings {
    /// The id of the account the detail pane shows.
    pub(crate) fn selected_account_id(&self) -> Option<String> {
        self.selected_account().map(|a| a.id.clone())
    }

    pub(super) fn selected_account(&self) -> Option<&Account> {
        let accounts = &self.config.accounts;
        self.providers
            .selected
            .as_ref()
            .and_then(|id| accounts.iter().find(|a| &a.id == id))
            .or_else(|| accounts.first())
    }

    /// Shows account `id` in the detail pane. An open edit of another account closes unsaved.
    pub(crate) fn select_account(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.as_deref().is_some_and(|e| e != id) {
            self.reset_form(window, cx);
        }
        self.providers.selected = Some(id.to_owned());
        cx.notify();
    }

    /// After account `removed_ix` left the list: the row that took its place, else the new last row.
    pub(super) fn select_after_remove(&mut self, removed_ix: usize) {
        let accounts = &self.config.accounts;
        self.providers.selected = accounts
            .get(removed_ix.min(accounts.len().saturating_sub(1)))
            .map(|a| a.id.clone());
    }

    /// The detail pane's Log in look, `None` with no account selected.
    #[cfg(test)]
    pub(crate) fn detail_login_variant(&self, cx: &App) -> Option<crate::ui::Variant> {
        let a = self.selected_account()?;
        let status = self.login.read(cx).get(a);
        Some(login_variant(
            crate::workspace::login_status::Status::signed_out(status),
        ))
    }

    /// The add dialog's step, `None` while it is closed.
    pub(crate) fn add_step(&self) -> Option<AddStep> {
        self.providers.add_step
    }

    /// Whether the panes sit side by side in a window this wide. Read from the window in `render`, never from the
    /// last frame's layout (#213): the rail, the modal's margin and the page padding take the rest.
    fn side_by_side(window: &Window) -> bool {
        let modal_w = (window.viewport_size().width - px(80.)).min(px(1280.));
        let content_w = (modal_w - px(240.)).min(ui::SETTINGS_MAX_W) - px(64.);
        content_w >= px(LIST_W + DETAIL_MIN_W)
    }

    pub(super) fn render_accounts(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let body = if self.config.accounts.is_empty() {
            self.render_empty(cx)
        } else {
            let side = Self::side_by_side(window);
            let theme = cx.theme();
            div()
                .debug_selector(|| "providers-card".into())
                .child(
                    ui::group(theme).child(
                        if side {
                            h_flex().items_stretch()
                        } else {
                            v_flex()
                        }
                        .w_full()
                        .child(self.render_list(side, window, cx))
                        .child(self.render_detail(side, cx)),
                    ),
                )
                .into_any_element()
        };
        let machines = self.render_machines(cx);
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .items_start()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(heading(
                        "Providers",
                        "One account per Claude, Codex, Cursor or Antigravity login. Each keeps its own config folder, \
                         so logins never mix.",
                        cx,
                    )))
                    .child(
                        div().debug_selector(|| "providers-add".into()).child(
                            Button::new("providers-add")
                                .icon(SkyeIcon::Plus)
                                .ghost()
                                .small()
                                .tooltip("Add provider account")
                                .accessibility_label("Add provider account")
                                .track_focus(&self.providers.add_focus)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_add_dialog(window, cx)
                                })),
                        ),
                    ),
            )
            .child(body)
            .when(!machines.is_empty(), |d| {
                d.child(
                    v_flex()
                        .debug_selector(|| "providers-machines".into())
                        .children(machines),
                )
            })
            .into_any_element()
    }

    fn render_empty(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        div()
            .debug_selector(|| "providers-empty".into())
            .child(
                ui::group(cx.theme()).child(
                    v_flex()
                        .items_center()
                        .gap_3()
                        .py_10()
                        .child(ui::EmptyState::new("No provider accounts yet").hint(
                            "Add a Claude, Codex, Cursor or Antigravity login to run agents.",
                        ))
                        .child(
                            div().debug_selector(|| "providers-empty-add".into()).child(
                                Button::new("providers-empty-add")
                                    .primary()
                                    .small()
                                    .icon(SkyeIcon::Plus)
                                    .label("Add account")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_add_dialog(window, cx)
                                    })),
                            ),
                        ),
                ),
            )
            .into_any_element()
    }
}

/// The id a new account gets from its name and typed id (blank: the name's slug), or why Next can't go on.
pub(crate) fn validate_identity(
    name: &str,
    typed_id: &str,
    config: &AccountsConfig,
) -> Result<String, String> {
    let (name, typed) = (name.trim(), typed_id.trim());
    if name.is_empty() {
        return Err("Give the account a name.".into());
    }
    if !typed.is_empty() && super::accounts::slug(typed) != typed {
        return Err(
            "An id is lowercase letters, digits and single dashes, not at either end.".into(),
        );
    }
    let id = if typed.is_empty() {
        super::accounts::slug(name)
    } else {
        typed.to_owned()
    };
    if id.is_empty() {
        return Err("Add a letter or digit to the name, or type an id.".into());
    }
    if config.accounts.iter().any(|a| a.id == id) {
        return Err(format!("An account with id {id} exists; type another id."));
    }
    Ok(id)
}

#[cfg(test)]
mod validate_tests {
    use super::*;

    #[test]
    fn validate_identity_checks_name_slug_and_clash() {
        // A real folder: a literal like "/h" isn't absolute on Windows, and core refuses it.
        let home = tempfile::tempdir().expect("tempdir");
        let mut c = AccountsConfig::default();
        c.add_account(super::rig::account(
            "claude-pf",
            Provider::Claude,
            home.path(),
        ))
        .expect("add");
        assert!(validate_identity("", "", &c).is_err());
        assert!(
            validate_identity("Claude PF", "", &c).is_err(),
            "derived id clashes"
        );
        assert!(validate_identity("Team", "Bad Id!", &c).is_err());
        assert!(
            validate_identity("!!", "", &c).is_err(),
            "no id from that name"
        );
        assert_eq!(validate_identity("Team X", "", &c), Ok("team-x".into()));
        assert_eq!(validate_identity("Team", "t-2", &c), Ok("t-2".into()));
    }
}

#[cfg(test)]
#[path = "../providers_rig.rs"]
pub(crate) mod rig;

#[cfg(test)]
#[path = "../providers_add_dialog_test.rs"]
mod add_dialog_test;
#[cfg(test)]
#[path = "../providers_detail_test.rs"]
mod detail_test;
#[cfg(test)]
#[path = "../providers_empty_test.rs"]
mod empty_test;
#[cfg(test)]
#[path = "../providers_keys_test.rs"]
mod keys_test;
#[cfg(test)]
#[path = "../providers_name_test.rs"]
mod name_test;
#[cfg(test)]
#[path = "../providers_narrow_test.rs"]
mod narrow_test;
#[cfg(test)]
#[path = "../providers_panes_test.rs"]
mod panes_test;
#[cfg(test)]
#[path = "../providers_review_test.rs"]
mod review_test;
#[cfg(test)]
#[path = "../providers_row_test.rs"]
mod row_test;
