//! The user's answer (`analytics` in settings.toml) and the one-time question. Without the global (every test
//! window) the question never opens, as with first-run onboarding.

use super::{Start, build_sink};
use crate::ui::{self, Button};
use gpui::{App, AppContext as _, Global, InteractiveElement as _, Window, prelude::*, px};
use skyelab_core::AppSettings;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

struct Consent {
    settings: Option<PathBuf>,
    answer: Option<bool>,
    asked: bool,
}

/// Whether this run asks the question: a build that can send does; a debug build only with `SKYELAB_ANALYTICS_LOG`
/// set, so other live checks with a throwaway HOME get no modal.
fn asks(debug_build: bool, log: bool, sink: Option<super::Sink>) -> bool {
    sink.is_some() && (!debug_build || log)
}

impl Global for Consent {}

/// What the dialog and Settings → Privacy say is sent and what never is.
pub(crate) const WHAT_IS_SENT: &str = "SkyeLab sends anonymous usage events to PostHog: the pages and panes you \
     open, whether agent turns finish or fail and how long they take, token counts and cost, whether commits, pushes \
     and pull requests worked, and where SkyeLab crashed in its own code. Each install gets a random id that isn't \
     tied to you. It never sends prompts, replies, code, file or folder names, repos, branches, thread titles, \
     account names, emails, URLs or machine names.";

/// Reads the saved answer, starts this run's analytics and its sender, and flushes the last batch on quit.
pub(crate) fn install(settings: Option<PathBuf>, cx: &mut App) {
    let answer = settings
        .as_deref()
        .and_then(|p| AppSettings::load(p).ok())
        .and_then(|s| s.analytics);
    let log = std::env::var_os("SKYELAB_ANALYTICS_LOG")
        .filter(|v| cfg!(debug_assertions) && !v.is_empty())
        .map(PathBuf::from);
    let log_set = log.is_some();
    super::start(Start {
        consent: answer,
        sink: build_sink(),
        dir: skyelab_core::outside_clients::data_dir(),
        log,
    });
    super::start_sender();
    let asked = !asks(cfg!(debug_assertions), log_set, build_sink());
    cx.set_global(Consent {
        settings,
        answer,
        asked,
    });
    // Synchronously, in the closure: GPUI gives quit futures 200 ms, too short for a TLS handshake.
    cx.on_app_quit(|_| {
        super::flush(super::QUIT_LIMIT);
        async {}
    })
    .detach();
}

/// Whether the user said yes.
pub(crate) fn consent_on(cx: &App) -> bool {
    cx.try_global::<Consent>()
        .is_some_and(|c| c.answer == Some(true))
}

/// Saves the answer and applies it now.
pub(crate) fn set_consent(on: bool, cx: &mut App) -> gpui::Task<anyhow::Result<()>> {
    let path = cx.try_global::<Consent>().and_then(|c| c.settings.clone());
    if cx.has_global::<Consent>() {
        cx.global_mut::<Consent>().answer = Some(on);
    }
    if on {
        super::turn_on();
    } else {
        super::turn_off();
    }
    // Two quick flips save in click order: a save that is no longer the newest skips itself under the lock.
    static NEWEST: AtomicU64 = AtomicU64::new(0);
    static SAVING: Mutex<()> = Mutex::new(());
    let mine = NEWEST.fetch_add(1, Ordering::SeqCst) + 1;
    cx.background_spawn(async move {
        let _held = SAVING.lock().unwrap_or_else(PoisonError::into_inner);
        match path {
            Some(p) if NEWEST.load(Ordering::SeqCst) == mine => {
                AppSettings::update(&p, |s| s.analytics = Some(on)).map(drop)
            }
            _ => Ok(()),
        }
    })
}

/// Opens the question in `window` once per run, when it was never answered and this run asks it ([`asks`]).
pub(crate) fn ask_if_needed(window: &mut Window, cx: &mut App) {
    let unasked = cx
        .try_global::<Consent>()
        .is_some_and(|c| c.answer.is_none() && !c.asked);
    if !unasked {
        return;
    }
    cx.global_mut::<Consent>().asked = true;
    ui::open_dialog(window, cx, |dialog, _, _| {
        dialog
            .w(px(480.))
            .title("Help improve SkyeLab?")
            .child(
                ui::v_flex()
                    .gap_2()
                    .child(ui::body_text("analytics-consent-what", WHAT_IS_SENT))
                    .child(ui::body_text(
                        "analytics-consent-nothing",
                        "Nothing is sent unless you say yes. Change it any time in Settings → Privacy.",
                    )),
            )
            // Escape or the ✕ count as Not now: the question is asked once.
            .on_close(|_, _, cx| {
                if cx
                    .try_global::<Consent>()
                    .is_some_and(|c| c.answer.is_none())
                {
                    answer(false, cx);
                }
            })
            .footer(
                ui::dialog_footer()
                    .child(
                        Button::new("analytics-consent-not-now")
                            .outline()
                            .small()
                            .label("Not now")
                            .on_click(|_, window, cx| {
                                answer(false, cx);
                                ui::close_dialog(window, cx);
                            }),
                    )
                    .child(
                        Button::new("analytics-consent-share")
                            .debug_selector(|| "analytics-consent-share".into())
                            .primary()
                            .small()
                            .label("Share usage data")
                            .on_click(|_, window, cx| {
                                answer(true, cx);
                                ui::close_dialog(window, cx);
                            }),
                    ),
            )
    });
}

fn answer(on: bool, cx: &mut App) {
    let save = set_consent(on, cx);
    cx.spawn(async move |_| {
        if let Err(e) = save.await {
            eprintln!("saving the analytics answer: {e:#}");
        }
    })
    .detach();
}

#[cfg(test)]
#[test]
fn only_a_build_that_can_send_or_logs_asks() {
    use super::Sink;
    assert!(asks(false, false, Some(Sink::Network("phc_x"))));
    assert!(!asks(false, false, None));
    assert!(
        !asks(true, false, Some(Sink::Log)),
        "a debug live check without the log gets no modal"
    );
    assert!(asks(true, true, Some(Sink::Log)));
}

#[cfg(test)]
mod consent_body_a11y_test;
