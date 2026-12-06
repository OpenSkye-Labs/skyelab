//! Providers' detail pane (T3's selected-instance panel): the account's header with Edit, its sign-in with Log in,
//! its config and GitHub folders, and Remove last, so no key from the list lands on it. Edit turns the pane into the
//! account form; Save writes accounts.toml.

use super::*;
use crate::ui::Icon;
use crate::ui::TestSupportExt as _;
use crate::workspace::login_status::Status;
use gpui::AnyElement;

/// Log in's look: primary while signed out (the account's next step), else outline. A ghost Log in again read as
/// plain text beside a filled Log in (#254).
pub(in crate::settings) fn login_variant(signed_out: bool) -> crate::ui::Variant {
    if signed_out {
        crate::ui::Variant::Primary
    } else {
        crate::ui::Variant::Outline
    }
}

impl Settings {
    pub(super) fn render_detail(&self, side: bool, cx: &mut Context<Self>) -> AnyElement {
        let pane = v_flex()
            .id("providers-detail")
            .debug_selector(|| "providers-detail".into())
            .min_w_0()
            .map(|d| if side { d.flex_1() } else { d.w_full() });
        let Some(a) = self.selected_account().cloned() else {
            return pane.into_any_element();
        };
        if self.editing.as_deref() == Some(a.id.as_str()) {
            return pane
                .p_4()
                .child(self.render_form(Some(&a), cx))
                .into_any_element();
        }
        pane.child(self.detail_header(&a, cx))
            .child(self.detail_sign_in(&a, cx))
            .child(
                self.detail_row(
                    "Config folder",
                    "Where this login lives. Agents on this account get only it.",
                    super::super::widgets::path_line(format!("dir-{}", a.id), &a.config_dir, cx)
                        .into_any_element(),
                    cx,
                ),
            )
            .child(self.detail_row(
                "GitHub",
                "Its own gh login for push and pull requests.",
                self.detail_gh(&a, cx),
                cx,
            ))
            .child(self.detail_remove(&a, cx))
            .into_any_element()
    }

    fn detail_header(&self, a: &Account, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let edit = EditAccount { id: a.id.clone() };
        h_flex()
            .gap_3()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(theme.border.opacity(0.5))
            .child(provider_mark(
                a.provider,
                ui::account_color_in(cx, &a.id),
                cx,
            ))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "providers-detail-name-{}",
                                a.id
                            )))
                            .role(gpui::accesskit::Role::Heading)
                            .aria_label(a.label.clone())
                            .truncate()
                            .text_size(ui::SECTION)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(a.label.clone())
                            .test_support(),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(a.provider.label())
                            .child("·")
                            .child(ui::mono(a.id.clone(), theme).text_size(ui::META)),
                    ),
            )
            .child(
                div()
                    .debug_selector({
                        let s = format!("edit-{}", a.id);
                        move || s
                    })
                    .child(
                        Button::new(SharedString::from(format!("edit-{}", a.id)))
                            .icon(SkyeIcon::PenLine)
                            .label("Edit")
                            .accessibility_label(format!("Edit account {}", a.label))
                            .small()
                            .outline()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.edit_account(&edit, window, cx)
                            })),
                    ),
            )
            .into_any_element()
    }

    /// A detail row: label and description left, the value or control right (T3's settings row).
    fn detail_row(&self, title: &str, about: &str, value: AnyElement, cx: &App) -> AnyElement {
        h_flex()
            .id(SharedString::from(format!("detail-{title}")))
            .role(gpui::accesskit::Role::Group)
            .aria_label(title.to_string())
            .gap_6()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.5))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .child(super::super::widgets::label(title, about, cx)),
            )
            .child(div().min_w_0().max_w(px(320.)).child(value))
            .into_any_element()
    }

    fn detail_sign_in(&self, a: &Account, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let login = self.login.read(cx).get(a);
        let signed_in = matches!(login, Some(Status::SignedIn(_)));
        let (words, color, why) = Status::label(login, theme);
        let label = if signed_in { "Log in again" } else { "Log in" };
        let key = format!("{}-login-{}", a.provider.label().to_lowercase(), a.id);
        let cmd = match a.provider {
            Provider::Claude => "claude auth login with this account's CLAUDE_CONFIG_DIR",
            Provider::Codex => "codex login with this account's CODEX_HOME",
            Provider::Cursor => "cursor-agent login with this account's CURSOR_CONFIG_DIR",
            Provider::Antigravity => "agy acp --login with this account's GEMINI_HOME",
        };
        let id = a.id.clone();
        let selector = key.clone();
        let control = h_flex()
            .gap_3()
            .child(
                div()
                    .id(SharedString::from(format!("detail-status-{}", a.id)))
                    .min_w_0()
                    .truncate()
                    .text_size(ui::META)
                    .text_color(color)
                    .child(words)
                    .when_some(why, |d, why| d.tooltip(ui::Tooltip::text(why))),
            )
            .child(
                div().debug_selector(move || selector).child(
                    Button::new(SharedString::from(key))
                        .label(label)
                        .accessibility_label(format!("{label}: {}", a.label))
                        .tooltip(format!("Opens a terminal running {cmd}"))
                        .small()
                        .variant(login_variant(Status::signed_out(login)))
                        .track_focus(&self.providers.login_focus)
                        .on_click(cx.listener(move |this, _, _, cx| this.log_in(&id, cx))),
                ),
            )
            .into_any_element();
        self.detail_row(
            "Sign-in",
            "The login agents on this account run with.",
            control,
            cx,
        )
    }

    /// The account's GitHub folder and its login (Source control's check), or that it has none.
    fn detail_gh(&self, a: &Account, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let Some(dir) = a.gh_config_dir.as_ref() else {
            return div()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child("Not set")
                .into_any_element();
        };
        let (text, color) = match (self.gh_logins.get(&a.id), self.gh_errors.get(&a.id)) {
            (Some(Some(login)), _) => (
                format!("Signed in as {login}"),
                ui::ink(theme, theme.success),
            ),
            (Some(None), _) => ("Not signed in".to_owned(), ui::ink(theme, theme.warning)),
            (None, Some(_)) => ("Couldn't check".to_owned(), theme.muted_foreground),
            (None, None) => ("Checking…".to_owned(), theme.muted_foreground),
        };
        v_flex()
            .items_end()
            .gap_1()
            .child(super::super::widgets::path_line(
                format!("gh-dir-{}", a.id),
                dir,
                cx,
            ))
            .child(
                h_flex()
                    .gap_1p5()
                    .text_size(ui::META)
                    .text_color(color)
                    .child(Icon::new(SkyeIcon::Github).size_3())
                    .child(text),
            )
            .into_any_element()
    }

    fn detail_remove(&self, a: &Account, cx: &mut Context<Self>) -> AnyElement {
        let remove = RemoveAccount { id: a.id.clone() };
        let selector = format!("remove-account-{}", a.id);
        let control = div()
            .debug_selector(move || selector)
            .child(
                Button::new(SharedString::from(format!("remove-account-{}", a.id)))
                    .icon(SkyeIcon::Trash)
                    .label("Remove")
                    .accessibility_label(format!("Remove account {}", a.label))
                    .small()
                    .outline()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.remove_account(&remove, window, cx)
                    })),
            )
            .into_any_element();
        self.detail_row(
            "Remove account",
            "Takes it out of SkyeLab. Its config folder and login stay on disk.",
            control,
            cx,
        )
    }
}
