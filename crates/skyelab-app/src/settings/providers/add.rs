//! "Add provider account" (T3's Add provider dialog, `AddProviderInstanceDialog.tsx`): Provider, then Account (name
//! and id, checked at Next), then Folders, ending in Add or Add and log in. It fills the same form inputs as Edit and
//! saves through `save_account`, so there is one way an account gets written.

use super::*;
use crate::ui::TestSupportExt as _;
use crate::ui::TextField;
use gpui::{AnyElement, WeakEntity};

/// The add dialog's steps, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AddStep {
    Provider,
    Account,
    Folders,
}

impl AddStep {
    fn number(self) -> usize {
        match self {
            AddStep::Provider => 1,
            AddStep::Account => 2,
            AddStep::Folders => 3,
        }
    }

    fn name(self) -> &'static str {
        match self {
            AddStep::Provider => "Provider",
            AddStep::Account => "Account",
            AddStep::Folders => "Folders",
        }
    }
}

fn about(p: Provider) -> &'static str {
    match p {
        Provider::Claude => "Claude Code",
        Provider::Codex => "Codex CLI",
        Provider::Cursor => "Cursor CLI",
        Provider::Antigravity => "Antigravity CLI",
    }
}

/// The dialog's body: drawn from the Settings it adds to.
struct AddDialog {
    settings: WeakEntity<Settings>,
}

impl Settings {
    /// Opens "Add provider account" at its first step. An open edit closes unsaved, so the dialog only ever adds.
    pub(crate) fn open_add_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_form(window, cx);
        // The dialog gives the focus back to what held it, and a mouse press on an opener doesn't take it.
        window.focus(&self.providers.add_focus, cx);
        self.error = self.locked.clone();
        self.providers.add_step = Some(AddStep::Provider);
        self.providers.add_error = None;
        let weak = cx.weak_entity();
        let body = cx.new(|_| AddDialog {
            settings: weak.clone(),
        });
        crate::ui::open_dialog(window, cx, move |d, _, cx| {
            let step = weak
                .upgrade()
                .and_then(|s| s.read(cx).add_step())
                .unwrap_or(AddStep::Provider);
            let closing = weak.clone();
            d.w(px(560.))
                .title("Add provider account")
                .child(body.clone())
                .footer(footer(step, weak.clone()))
                .on_close(move |_, _, cx| {
                    let s = closing.clone();
                    // Deferred: Add closes the dialog from inside a Settings update.
                    cx.defer(move |cx| {
                        let _ = s.update(cx, |s, cx| {
                            s.providers.add_step = None;
                            s.providers.add_error = None;
                            cx.notify();
                        });
                    });
                })
        });
        cx.notify();
    }

    fn add_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = match self.providers.add_step {
            Some(AddStep::Provider) => AddStep::Account,
            Some(AddStep::Account) => match self.check_identity(cx) {
                Ok(_) => AddStep::Folders,
                Err(why) => {
                    self.providers.add_error = Some(why);
                    return cx.notify();
                }
            },
            _ => return,
        };
        self.providers.add_error = None;
        self.providers.add_step = Some(next);
        self.focus_step(window, cx);
        cx.notify();
    }

    /// The button pressed to change steps may not be drawn on the next one: the focus moves to that step's first
    /// field. The Provider step keeps it on Back, which stays drawn there, disabled.
    fn focus_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = match self.providers.add_step {
            Some(AddStep::Account) => &self.label_input,
            Some(AddStep::Folders) => &self.dir_input,
            _ => return,
        };
        field.update(cx, |s, cx| s.focus(window, cx));
    }

    fn add_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.providers.add_step = match self.providers.add_step {
            Some(AddStep::Folders) => Some(AddStep::Account),
            _ => Some(AddStep::Provider),
        };
        self.providers.add_error = None;
        self.focus_step(window, cx);
        cx.notify();
    }

    fn check_identity(&self, cx: &App) -> Result<String, String> {
        let name = self.label_input.read(cx).value();
        let id = self.id_input.read(cx).value();
        validate_identity(&name, &id, &self.config)
    }

    /// Saves the new account, selects it and closes the dialog; `log_in` also opens its login terminal.
    fn add_finish(&mut self, log_in: bool, window: &mut Window, cx: &mut Context<Self>) {
        let id = match self.check_identity(cx) {
            Ok(id) => id,
            Err(why) => {
                self.providers.add_error = Some(why);
                self.providers.add_step = Some(AddStep::Account);
                return cx.notify();
            }
        };
        self.save_account(&SaveAccount, window, cx);
        if !self.config.accounts.iter().any(|a| a.id == id) {
            return; // the save failed: the dialog shows why
        }
        self.providers.selected = Some(id.clone());
        crate::ui::close_dialog(window, cx);
        if log_in {
            self.log_in(&id, cx);
        }
    }
}

type Act = fn(&mut Settings, &mut Window, &mut Context<Settings>);

/// A footer button that runs `act` on Settings, wrapped so tests find it by `id`.
fn act_button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    disabled: bool,
    settings: &WeakEntity<Settings>,
    act: Act,
) -> AnyElement {
    let s = settings.clone();
    div()
        .debug_selector(move || id.into())
        .child(
            Button::new(id)
                .label(label)
                .small()
                .disabled(disabled)
                .variant(if primary {
                    crate::ui::Variant::Primary
                } else {
                    crate::ui::Variant::Outline
                })
                .on_click(move |_, window, cx| {
                    let _ = s.update(cx, |s, cx| act(s, window, cx));
                }),
        )
        .into_any_element()
}

fn footer(step: AddStep, settings: WeakEntity<Settings>) -> AnyElement {
    let s = &settings;
    crate::ui::dialog_footer()
        .child(crate::ui::dialog_cancel("add-provider-cancel").small())
        .child(act_button(
            "add-provider-back",
            "Back",
            false,
            step == AddStep::Provider,
            s,
            |s, w, cx| s.add_back(w, cx),
        ))
        .map(|d| match step {
            AddStep::Folders => d
                .child(act_button(
                    "add-provider-add",
                    "Add account",
                    false,
                    false,
                    s,
                    |s, w, cx| s.add_finish(false, w, cx),
                ))
                .child(act_button(
                    "add-provider-add-login",
                    "Add and log in",
                    true,
                    false,
                    s,
                    |s, w, cx| s.add_finish(true, w, cx),
                )),
            _ => d.child(act_button(
                "add-provider-next",
                "Next",
                true,
                false,
                s,
                |s, w, cx| s.add_next(w, cx),
            )),
        })
        .into_any_element()
}

impl Render for AddDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(settings) = self.settings.upgrade() else {
            return div().into_any_element();
        };
        let s = settings.read(cx);
        let step = s.add_step().unwrap_or(AddStep::Provider);
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, ui::ink(theme, theme.danger));
        // A failed save (a locked or unreadable accounts.toml) shows here: the page's banner is under the dialog.
        let failed = (step == AddStep::Folders)
            .then(|| s.error.clone())
            .flatten();
        let body = match step {
            AddStep::Provider => self.providers_step(s.provider, cx),
            AddStep::Account => account_step(s, cx),
            AddStep::Folders => folders_step(s, &self.settings, cx),
        };
        v_flex()
            .gap_4()
            .child(div().text_size(ui::META).text_color(muted).child(format!(
                "Step {} of 3 · {}",
                step.number(),
                step.name()
            )))
            .child(body)
            .children(failed.map(|why| {
                div()
                    .id("add-provider-save-error")
                    .role(gpui::accesskit::Role::Label)
                    .aria_label(why.clone())
                    .text_size(ui::META)
                    .text_color(danger)
                    .child(why)
                    .test_support()
            }))
            .into_any_element()
    }
}

impl AddDialog {
    /// Four provider cards, two a row; the picked one is outlined in the accent.
    fn providers_step(&self, picked: Provider, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .gap_2()
            .children(Provider::ALL.chunks(2).map(|pair| {
                h_flex()
                    .items_stretch()
                    .gap_2()
                    .children(pair.iter().map(|&p| self.provider_card(p, picked == p, cx)))
            }))
            .into_any_element()
    }

    fn provider_card(&self, p: Provider, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let selector = format!("provider-pick-{}", p.label());
        let settings = self.settings.clone();
        let ring = theme.ring;
        ui::Pressable::new(SharedString::from(selector.clone()))
            .debug_selector(move || selector)
            .role(gpui::accesskit::Role::RadioButton)
            .aria_toggled(on.into())
            .accessibility_label(format!("{} — {}", p.label(), about(p)))
            .flex_1()
            .min_w_0()
            .justify_start()
            .gap_3()
            .p_3()
            .rounded(ui::RADIUS)
            .border_1()
            .border_color(if on { theme.primary } else { theme.border })
            .when(on, |d| d.bg(theme.primary.opacity(0.06)))
            .keyboard_ring(move |s| s.border_color(ring))
            .cursor_pointer()
            .child(provider_mark(
                p,
                if on {
                    theme.primary
                } else {
                    theme.muted_foreground
                },
                cx,
            ))
            .child(super::super::widgets::label(p.label(), about(p), cx))
            .on_click(move |_, _, cx| {
                let _ = settings.update(cx, |s, cx| {
                    s.provider = p;
                    cx.notify();
                });
            })
            .into_any_element()
    }
}

fn field(title: &str, hint: &str, input: AnyElement, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .gap_1p5()
        .child(
            h_flex()
                .gap_2()
                .text_size(ui::META)
                .child(
                    div()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(title.to_owned()),
                )
                .child(div().text_color(muted).child(hint.to_owned())),
        )
        .child(input)
        .into_any_element()
}

fn account_step(s: &Settings, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let danger = ui::ink(theme, theme.danger);
    v_flex()
        .gap_3()
        .child(field(
            "Name",
            "e.g. Work, Personal",
            div()
                .debug_selector(|| "add-provider-name".into())
                .child(TextField::new(&s.label_input).accessibility_label("Account name"))
                .into_any_element(),
            cx,
        ))
        .child(field(
            "Id",
            "optional: lowercase letters, digits and single dashes; empty takes the name's",
            TextField::new(&s.id_input)
                .accessibility_label("Account id")
                .into_any_element(),
            cx,
        ))
        .children(s.providers.add_error.clone().map(|why| {
            div()
                .id("add-provider-error")
                .debug_selector(|| "add-provider-error".into())
                .role(gpui::accesskit::Role::Label)
                .aria_label(why.clone())
                .text_size(ui::META)
                .text_color(danger)
                .child(why)
                .test_support()
        }))
        .into_any_element()
}

fn folders_step(s: &Settings, settings: &WeakEntity<Settings>, cx: &App) -> AnyElement {
    let pick = settings.clone();
    v_flex()
        .gap_3()
        .child(field(
            "Config folder",
            "where this login lives; empty takes the default",
            h_flex()
                .gap_2()
                .child(div().flex_1().min_w_0().child(
                    TextField::new(&s.dir_input).accessibility_label("Account config folder"),
                ))
                .child(
                    Button::new("pick-config-dir")
                        .outline()
                        .icon(SkyeIcon::FolderOpen)
                        .label("Choose…")
                        .on_click(move |_, window, cx| {
                            let _ = pick.update(cx, |s, cx| s.pick_config_dir(window, cx));
                        }),
                )
                .into_any_element(),
            cx,
        ))
        .child(field(
            "GitHub folder",
            "optional: its own gh login for push and pull requests",
            TextField::new(&s.gh_input)
                .accessibility_label("GitHub config folder")
                .into_any_element(),
            cx,
        ))
        .into_any_element()
}
