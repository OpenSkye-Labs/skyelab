//! Settings → Threads: the defaults new threads start with, from `settings.toml`, shared app-wide.

use gpui::{App, AppContext as _, Global, Task};
use skyelab_core::{
    AppSettings, DiffSettings, HtmlWidth, TerminalSettings, ThreadSettings, VisualReplySettings,
};
use std::path::PathBuf;

/// The loaded Threads settings and the file they save to.
pub(crate) struct ThreadPrefs {
    pub path: Option<PathBuf>,
    pub settings: ThreadSettings,
    /// The Changes tab's toggles, saved under `[diff]`.
    pub diff: DiffSettings,
    /// Settings → General's terminal switch, saved under `[terminal]`.
    pub terminal: TerminalSettings,
    /// Settings → Chat → Visual replies, saved under `[visual_replies]`.
    pub visual: VisualReplySettings,
    /// Dictation languages allowed to go to Apple's servers, saved as `dictation_server_locales`.
    pub dictation_locales: Vec<String>,
}

impl Global for ThreadPrefs {}

/// Loads Settings → Threads from `path` (the app's `settings.toml`; a missing or unreadable file gives the defaults).
pub(crate) fn install(path: Option<PathBuf>, cx: &mut App) {
    let loaded = path
        .as_deref()
        .and_then(|p| AppSettings::load(p).ok())
        .unwrap_or_default();
    cx.set_global(super::super::saved_views::SidebarViews(
        loaded.sidebar_views,
    ));
    cx.set_global(ThreadPrefs {
        path,
        settings: loaded.threads,
        diff: loaded.diff,
        terminal: loaded.terminal,
        visual: loaded.visual_replies,
        dictation_locales: loaded.dictation_server_locales,
    });
}

/// The settings.toml every preference saves to (`None` in tests and on an OS with no config dir).
pub(crate) fn path(cx: &App) -> Option<PathBuf> {
    cx.try_global::<ThreadPrefs>().and_then(|p| p.path.clone())
}

/// The settings now. With none installed (a test window), titles are off: no setting turned them on.
pub(crate) fn get(cx: &App) -> ThreadSettings {
    cx.try_global::<ThreadPrefs>().map_or_else(
        || ThreadSettings {
            generate_titles: false,
            ..Default::default()
        },
        |p| p.settings.clone(),
    )
}

/// A fresh install (no settings.toml and no projects in `store`) starts new threads on Full access (#310): it saves
/// that as the app's default, now and on the UI thread, so a later save (the window frame) finds it. Anything unsure
/// (a settings file that can't be read for presence, a store with projects) keeps Ask, as an install from before did.
pub(crate) fn fresh_install_mode(store: &super::super::SharedStore, cx: &mut App) {
    let no_projects = store
        .lock()
        .is_ok_and(|s| s.list_projects().is_ok_and(|p| p.is_empty()));
    start_fresh_install(no_projects, cx);
}

/// [`fresh_install_mode`] with the store's answer.
pub(crate) fn start_fresh_install(no_projects: bool, cx: &mut App) {
    let Some(p) = path(cx) else { return };
    if !no_projects || !matches!(p.try_exists(), Ok(false)) {
        return;
    }
    let mode = Some(FRESH_INSTALL_MODE.as_str().to_owned());
    if let Err(e) = AppSettings::update(&p, |s| s.threads.permission_mode = mode.clone()) {
        eprintln!("saving the fresh install's permission mode: {e:#}");
    }
    // `path` came from the installed global, so it is there.
    cx.global_mut::<ThreadPrefs>().settings.permission_mode = mode;
}

/// Where a fresh install's new threads start, as T3's do (#310, reversing #126): saved as the app's pick on first
/// launch, so Settings → Chat shows it and an existing install's choice (or its Ask) is kept.
pub(crate) const FRESH_INSTALL_MODE: skyelab_agent::Mode = skyelab_agent::Mode::Bypass;

/// The permission mode a new thread in project folder `dir` starts in: the project's or the app's pick, else Ask (an
/// install from before #310 with no pick). An unknown value reads as Ask.
pub(crate) fn new_thread_mode(
    settings: &ThreadSettings,
    dir: &std::path::Path,
) -> skyelab_agent::Mode {
    settings
        .for_project(dir)
        .permission_mode
        .as_deref()
        .map_or(skyelab_agent::Mode::Default, skyelab_agent::Mode::parse)
}

/// Applies `change` to the settings now, and to the file's `[threads]` as it is on disk, so an outside edit to
/// another field (a project table edited by hand) survives the save.
pub(crate) fn edit(
    change: impl Fn(&mut ThreadSettings) + Send + 'static,
    cx: &mut App,
) -> Task<anyhow::Result<()>> {
    let mut next = get(cx);
    change(&mut next);
    let path = path(cx);
    cx.set_global(ThreadPrefs {
        path: path.clone(),
        settings: next,
        diff: get_diff(cx),
        terminal: get_terminal(cx),
        visual: visual_replies(cx),
        dictation_locales: cx
            .try_global::<ThreadPrefs>()
            .map(|p| p.dictation_locales.clone())
            .unwrap_or_default(),
    });
    cx.background_spawn(async move {
        match path {
            Some(p) => AppSettings::update(&p, |s| change(&mut s.threads)).map(drop),
            None => Ok(()),
        }
    })
}

/// The Changes tab's toggles now (the defaults with none installed).
pub(crate) fn get_diff(cx: &App) -> DiffSettings {
    cx.try_global::<ThreadPrefs>()
        .map_or_else(DiffSettings::default, |p| p.diff)
}

/// Uses `diff` from now on and saves it into the file as it is on disk (other settings untouched).
pub(crate) fn save_diff(diff: DiffSettings, cx: &mut App) -> Task<anyhow::Result<()>> {
    let path = match cx.try_global::<ThreadPrefs>() {
        Some(p) => p.path.clone(),
        None => {
            cx.set_global(ThreadPrefs {
                path: None,
                settings: get(cx),
                diff,
                terminal: get_terminal(cx),
                visual: visual_replies(cx),
                dictation_locales: Vec::new(),
            });
            return Task::ready(Ok(()));
        }
    };
    cx.global_mut::<ThreadPrefs>().diff = diff;
    cx.background_spawn(async move {
        match path {
            Some(p) => AppSettings::update(&p, |s| s.diff = diff).map(drop),
            None => Ok(()),
        }
    })
}

/// The terminal settings now (the defaults with none installed: confirmation on).
pub(crate) fn get_terminal(cx: &App) -> TerminalSettings {
    cx.try_global::<ThreadPrefs>()
        .map_or_else(TerminalSettings::default, |p| p.terminal)
}

/// Uses `terminal` from now on and saves it into the file as it is on disk (other settings untouched).
pub(crate) fn save_terminal(terminal: TerminalSettings, cx: &mut App) -> Task<anyhow::Result<()>> {
    let path = path(cx);
    if cx.try_global::<ThreadPrefs>().is_none() {
        install(None, cx);
    }
    cx.global_mut::<ThreadPrefs>().terminal = terminal;
    cx.background_spawn(async move {
        match path {
            Some(p) => AppSettings::update(&p, |s| s.terminal = terminal).map(drop),
            None => Ok(()),
        }
    })
}

/// Settings → Chat → Visual replies (the defaults with none installed).
pub(crate) fn visual_replies(cx: &App) -> VisualReplySettings {
    cx.try_global::<ThreadPrefs>()
        .map_or_else(VisualReplySettings::default, |p| p.visual.clone())
}

/// The hosts a visual reply's page may load scripts, styles and fonts from (the defaults with none installed). The
/// page checks each again.
pub(crate) fn page_hosts(cx: &App) -> Vec<String> {
    visual_replies(cx).allowed_hosts
}

/// Preferred layout width for inline visual reply cards (defaults to [`HtmlWidth::Standard`]).
pub(crate) fn html_width(cx: &App) -> HtmlWidth {
    cx.try_global::<ThreadPrefs>()
        .map_or_else(HtmlWidth::default, |p| p.visual.width)
}

/// Uses `width` from now on and saves it into the file as it is on disk. Every window redraws so open visual reply
/// cards re-render at the new width.
pub(crate) fn save_html_width(width: HtmlWidth, cx: &mut App) -> Task<anyhow::Result<()>> {
    let path = path(cx);
    if cx.try_global::<ThreadPrefs>().is_none() {
        install(None, cx);
    }
    cx.global_mut::<ThreadPrefs>().visual.width = width;
    cx.refresh_windows();
    cx.background_spawn(async move {
        match path {
            Some(p) => AppSettings::update(&p, |s| s.visual_replies.width = width).map(drop),
            None => Ok(()),
        }
    })
}

/// Uses `hosts` from now on (only a user's action calls this: Settings or a card's Allow) and saves it into the file
/// as it is on disk. Every window redraws, so cards shot under the old list are shot again.
pub(crate) fn save_page_hosts(hosts: Vec<String>, cx: &mut App) -> Task<anyhow::Result<()>> {
    let path = path(cx);
    if cx.try_global::<ThreadPrefs>().is_none() {
        install(None, cx);
    }
    cx.global_mut::<ThreadPrefs>().visual.allowed_hosts = hosts.clone();
    cx.refresh_windows();
    cx.background_spawn(async move {
        match path {
            Some(p) => {
                AppSettings::update(&p, |s| s.visual_replies.allowed_hosts = hosts).map(drop)
            }
            None => Ok(()),
        }
    })
}

/// The user allowed dictation in `locale` to be recognized on Apple's servers.
pub(crate) fn allows_server_dictation(locale: &str, cx: &App) -> bool {
    cx.try_global::<ThreadPrefs>().is_some_and(|p| {
        p.dictation_locales
            .iter()
            .any(|l| skyelab_core::same_locale(l, locale))
    })
}

/// Saves `locale` as allowed for server dictation; this session counts it only once the file has it, so a failed save
/// asks again next time.
pub(crate) fn allow_server_dictation(locale: String, cx: &mut App) -> Task<anyhow::Result<()>> {
    let path = path(cx);
    cx.spawn(async move |cx| -> anyhow::Result<()> {
        let saved = cx
            .background_spawn(async move {
                match path {
                    Some(p) => AppSettings::update(&p, |s| {
                        s.allow_server_dictation(&locale);
                        s.dictation_server_locales.clone()
                    })
                    .map(|(_, l)| l),
                    None => {
                        let mut s = AppSettings::default();
                        s.allow_server_dictation(&locale);
                        Ok(s.dictation_server_locales)
                    }
                }
            })
            .await?;
        cx.update(|cx| {
            if cx.try_global::<ThreadPrefs>().is_none() {
                install(None, cx);
            }
            let p = cx.global_mut::<ThreadPrefs>();
            for l in saved {
                if !p
                    .dictation_locales
                    .iter()
                    .any(|m| skyelab_core::same_locale(m, &l))
                {
                    p.dictation_locales.push(l);
                }
            }
        });
        Ok(())
    })
}

/// Restore defaults (Settings → Chat): every server-side dictation language asks again.
pub(crate) fn clear_server_dictation(cx: &mut App) -> Task<anyhow::Result<()>> {
    let path = path(cx);
    if cx.has_global::<ThreadPrefs>() {
        cx.global_mut::<ThreadPrefs>().dictation_locales.clear();
    }
    cx.background_spawn(async move {
        match path {
            Some(p) => AppSettings::update(&p, |s| s.dictation_server_locales.clear()).map(drop),
            None => Ok(()),
        }
    })
}
