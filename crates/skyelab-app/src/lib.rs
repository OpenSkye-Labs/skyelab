mod analytics;
#[cfg(test)]
mod analytics_crash_test;
#[cfg(test)]
mod analytics_queue_test;
#[cfg(test)]
mod analytics_test;
mod debug_mode;
use skyelab_ui::debug_renders;
mod environment;
mod keymap;
mod login_cache;
mod machine_models;
mod machine_resources;
mod palette;
#[cfg(test)]
#[path = "quit_key_test.rs"]
mod quit_key_test;
mod remote;
mod settings;
mod startup;
#[cfg(test)]
mod test_wait;
#[cfg(test)]
mod test_wait_watch_test;
mod ui;
mod updates;
#[cfg(test)]
mod updates_test;
mod verify_actions;
#[cfg(debug_assertions)]
mod verify_remote;
mod window_layout;
mod workspace;

use gpui::{App, AppContext as _, Bounds, actions, px, size};
use skyelab_core::{AccountsConfig, AppSettings};
#[cfg(test)]
use startup::store_path;
use startup::{
    MCP_BRIDGE_ARG, MCP_PROXY_FLAG, agent_bin, claim_instance, device_key, load_accounts,
    open_store, orchestration, seed_dev_accounts, tailnet, window_options,
};
use std::sync::{Arc, Mutex};

/// Opens a workspace window when none is left (the dock, the menu).
struct FreshWindow(std::rc::Rc<dyn Fn(&mut App)>);

impl gpui::Global for FreshWindow {}

actions!(skyelab, [Quit]);

/// The app's own keys, then the user's keybindings file over them (the keymap keeps only the bindings made before it
/// starts, so nothing binds a key after this), then the menus, which show the keys bound by then.
fn init_keys(path: Option<std::path::PathBuf>, cx: &mut App) {
    cx.on_action(|_: &Quit, cx| workspace::quit_guard::request_quit(cx));
    // Off macOS ctrl-q belongs to the shell (XON), and the window's close button quits.
    if cfg!(target_os = "macos") {
        cx.bind_keys([gpui::KeyBinding::new("cmd-q", Quit, None)]);
    }
    keymap::init(path, cx);
    app_menus(cx);
}

/// The macOS menus (other OSes have no app menu bar): New Window, Check for Updates, Settings, Quit, and File's
/// Close Window (T3's: no shortcut, ⌘W closes a tab).
fn app_menus(cx: &mut App) {
    use gpui::{Menu, MenuItem};
    cx.set_menus([
        Menu {
            name: "SkyeLab".into(),
            items: vec![
                MenuItem::action("New Window", workspace::NewWindow),
                MenuItem::action("Check for Updates…", updates::CheckForUpdates),
                MenuItem::action("Settings…", workspace::OpenSettings),
                MenuItem::separator(),
                MenuItem::action("Quit SkyeLab", Quit),
            ],
            disabled: false,
        },
        Menu {
            name: "File".into(),
            items: vec![MenuItem::action("Close Window", workspace::CloseWindow)],
            disabled: false,
        },
    ]);
    // The Dock icon's own Quit bypasses the quit dialog; this one asks (background mode has no window to quit from).
    cx.set_dock_menu(vec![MenuItem::action("Quit SkyeLab", Quit)]);
}

/// A second launch asked this copy to show itself: the first window comes forward, or one opens when none is left.
fn show_on_second_launch(instance: skyelab_core::instance::Instance, cx: &mut App) {
    let (tx, rx) = flume::unbounded::<()>();
    let spawned = std::thread::Builder::new()
        .name("skyelab-instance".into())
        .spawn(
            move || {
                while instance.wait_for_show().is_ok() && tx.send(()).is_ok() {}
            },
        );
    if let Err(e) = spawned {
        eprintln!("skyelab: a second launch can't reach this one: {e}");
        return;
    }
    cx.spawn(async move |cx| {
        while rx.recv_async().await.is_ok() {
            cx.update(|cx| {
                cx.activate(true);
                match workspace::window_handles(cx).first() {
                    Some(w) => _ = w.update(cx, |_, window, _| window.activate_window()),
                    None => {
                        if let Some(open) = cx.try_global::<FreshWindow>().map(|f| f.0.clone()) {
                            open(cx);
                        }
                    }
                }
            });
        }
    })
    .detach();
}

/// Starts the SkyeLab desktop application (or runs the `--mcp-proxy` helper mode).
pub fn run() {
    // Claude's PreToolUse hook (#129): stdin to stdout only, before anything reads or writes SkyeLab's dirs.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == skyelab_agent::pre_tool_hook::PRE_TOOL_HOOK_FLAG)
    {
        std::process::exit(skyelab_agent::pre_tool_hook::main());
    }
    // Codex's hidden-character hook (#131): stdin, its own socket and stdout only.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == skyelab_agent::codex_hook::CODEX_HOOK_FLAG)
    {
        // A non-UTF-8 argument reads as none: the hook then denies.
        let rest: Vec<String> = std::env::args_os()
            .skip(2)
            .take(2)
            .filter_map(|a| a.into_string().ok())
            .collect();
        std::process::exit(skyelab_agent::codex_hook::main(&rest));
    }
    debug_mode::mark_launch();
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == MCP_PROXY_FLAG)
    {
        if let Err(e) = skyelab_agent::mcp::proxy_main() {
            eprintln!("skyelab --mcp-proxy: {e:#}");
            std::process::exit(1);
        }
        return;
    }
    // `skyelab project …` / `skyelab thread …`: the command-line client, before the single-instance handoff, the store
    // or anything else that touches SkyeLab's dirs.
    if skyelab_agent::mcp::cli::is_cli(&std::env::args_os().skip(1).collect::<Vec<_>>()) {
        std::process::exit(skyelab_agent::mcp::cli::main());
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == MCP_BRIDGE_ARG)
    {
        // A non-UTF-8 argument reads as no valid --client, never a panic.
        let rest: Vec<String> = std::env::args_os()
            .skip(2)
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if let Err(e) = skyelab_agent::mcp::bridge::bridge_main(&rest) {
            eprintln!("skyelab mcp: {e:#}");
            std::process::exit(1);
        }
        return;
    }
    let instance = match claim_instance() {
        Some(skyelab_core::instance::Claim::Running) => {
            eprintln!(
                "SkyeLab is already running on this data dir; it was asked to show a window."
            );
            return;
        }
        Some(skyelab_core::instance::Claim::Unreachable(e)) => {
            eprintln!("SkyeLab is already running on this data dir but didn't answer: {e:#}");
            return;
        }
        Some(skyelab_core::instance::Claim::First(i)) => Some(i),
        None => None,
    };
    // Before any child starts: a Dock launch has only the system PATH.
    skyelab_core::login_shell::start();
    let path = AccountsConfig::default_path();
    seed_dev_accounts(path.as_deref());
    let (config, error) = load_accounts(path.as_deref());
    let switches = skyelab_core::debug::Switches::from_env();
    debug_mode::start_profilers(&switches);

    let app = gpui_platform::application().with_assets(ui::AppAssets);
    // A dock click with no window open opens one (macOS keeps running without windows).
    app.on_reopen(|cx| {
        if workspace::window_handles(cx).is_empty()
            && let Some(open) = cx.try_global::<FreshWindow>().map(|f| f.0.clone())
        {
            open(cx);
        }
    });
    app.run(move |cx: &mut App| {
        ui::init(cx);
        if let Err(e) = ui::install_theme(cx) {
            eprintln!("SkyeLab theme not loaded, using the default: {e:#}");
        }
        settings::init(cx);
        debug_mode::init(&switches, AppSettings::default_path(), cx);
        debug_mode::finish_on_quit(cx);
        skyelab_terminal::init(cx);
        workspace::init(cx);
        workspace::folder_watch::init(cx);
        // A T3 import's private copy that a crash left behind.
        cx.background_spawn(async { workspace::import_t3::sweep_scratch() })
            .detach();
        init_keys(skyelab_core::keymap::default_path(), cx);
        // The fake https remote's CA (`skyelab-git`'s `fake_https_remote` example), trusted by push and fetch only.
        #[cfg(debug_assertions)]
        if let Some(ca) = std::env::var_os("SKYELAB_GIT_CA_FILE") {
            skyelab_git::trust_test_ca(std::path::Path::new(&ca));
        }
        cx.set_global(workspace::GhBin(match std::env::var_os("SKYELAB_GH_BIN") {
            Some(bin) if cfg!(debug_assertions) => bin.into(),
            _ => "gh".into(),
        }));
        cx.set_global(workspace::CodexBin(agent_bin(
            std::env::var_os("SKYELAB_CODEX_BIN"),
            cfg!(debug_assertions),
            "codex",
        )));
        cx.set_global(workspace::CursorBin(agent_bin(
            std::env::var_os("SKYELAB_CURSOR_BIN"),
            cfg!(debug_assertions),
            "cursor-agent",
        )));
        cx.set_global(workspace::AntigravityBin(
            match std::env::var_os("SKYELAB_ANTIGRAVITY_BIN") {
                Some(bin) if cfg!(debug_assertions) => bin.into(),
                _ => skyelab_agent::antigravity::default_bin(),
            },
        ));
        if let Some(path) = &path {
            cx.set_global(workspace::AccountsFile(path.clone()));
        }
        // Home until a project is selected.
        let folder = dirs::home_dir().unwrap_or_default();
        let (mut store, store_error) = open_store();
        // Threads whose delete the last run didn't see out were purged on open: their checkpoints go too.
        let purged: Vec<_> = store
            .take_purged()
            .into_iter()
            .map(|t| {
                let project = store.project(t.project_id).ok().flatten().map(|p| p.path);
                (t, project)
            })
            .collect();
        cx.background_spawn(async move {
            for (thread, project) in purged {
                workspace::thread_checkpoints::forget(&thread, project.as_deref());
            }
        })
        .detach();
        let slot = remote::DaemonSlot::default();
        remote::push_events(&mut store, slot.clone());
        let store = Arc::new(Mutex::new(store));
        let (agents, calls) = remote::UiAgents::new();
        let tailnet: skyelab_daemon::SharedTailnet = Arc::new(tailnet());
        let device_key = skyelab_client::LazyDeviceKey::new(device_key);
        // One secret keys every account id this machine publishes (thread rows and its resources alike).
        let published = skyelab_core::published_id::secret_or_random(
            skyelab_core::outside_clients::data_dir().as_deref(),
        );
        let served: Arc<dyn skyelab_daemon::Backend> = Arc::new(
            skyelab_daemon::StoreBackend::shared(store.clone(), agents, path.clone())
                .with_published_ids(published.clone()),
        );
        // This machine's own source calls the very backend the daemon serves, so it gets the same checks.
        cx.set_global(workspace::LocalBackend(served.clone()));
        let daemon_config = skyelab_daemon::Config::default();
        #[cfg(debug_assertions)]
        let daemon_config =
            verify_remote::or_exit(verify_remote::daemon(daemon_config, &verify_remote::env));
        let host = remote::Host {
            settings_path: AppSettings::default_path(),
            tailnet: tailnet.clone(),
            config: daemon_config,
            backend: served,
            slot,
        };
        let remote = cx.new(|cx| remote::Remote::new(host, cx));
        let backend = workspace::Backend {
            store,
            claude_bin: agent_bin(
                std::env::var_os("SKYELAB_CLAUDE_BIN"),
                cfg!(debug_assertions),
                "claude",
            ),
        };
        machine_resources::install(
            backend.claude_bin.clone(),
            backend.store.clone(),
            path.clone(),
            published,
            cx,
        );
        if let (Some(settings), Some(data)) = (
            AppSettings::default_path(),
            skyelab_core::outside_clients::data_dir(),
        ) {
            workspace::outside_mcp::set_paths(&settings, &data, cx);
        }
        let orchestrate = orchestration(cx, backend.store.clone(), config.clone());
        // The last frame when it still shows on a connected display, else most of the primary display.
        let settings = AppSettings::default_path;
        workspace::thread_extras::prefs::install(settings(), cx);
        workspace::thread_extras::prefs::fresh_install_mode(&backend.store, cx);
        workspace::quit_guard::install(settings(), cx);
        workspace::resume_after_restart::install(settings(), cx);
        workspace::onboarding::first_run::install(settings(), cx);
        analytics::install(settings(), cx);
        ui::motion::follow_reduce_motion(cx);
        ui::themes::load(settings(), cx);
        workspace::scheduled::install(settings(), cx);
        let saved = AppSettings::default_path()
            .and_then(|p| AppSettings::load(&p).ok())
            .map(|s| s.saved_windows())
            .unwrap_or_default();
        let displays: Vec<_> = cx.displays().iter().map(|d| d.bounds()).collect();
        let visible = cx.primary_display().map_or_else(
            || Bounds::centered(None, size(px(1200.), px(800.)), cx),
            |d| d.visible_bounds(),
        );
        workspace::set_hub(Some(calls), orchestrate, cx);
        if let Some(dir) = skyelab_env::cache::default_dir() {
            cx.set_global(environment::ShellCacheDir(dir));
        }
        let setup_tailnet = tailnet.clone();
        #[cfg(debug_assertions)]
        let verify = verify_remote::or_exit(verify_remote::client(&verify_remote::env));
        cx.set_global(workspace::WindowKit {
            options: std::rc::Rc::new(window_options),
            setup: std::rc::Rc::new(move |ws, window, cx| {
                ws.set_remote(remote.clone(), None, window, cx);
                let mut options = environment::client_options(setup_tailnet.clone());
                #[cfg(debug_assertions)]
                if let Some(verify) = verify.clone() {
                    options = options.verify_remote(verify);
                }
                options.device_key = Some(device_key.clone());
                let tailnet = setup_tailnet.clone();
                ws.set_environments(tailnet, AppSettings::default_path(), options, window, cx);
                // Every window saves its frame and page; all of them open at the next launch.
                ws.restore_layout(AppSettings::default_path(), None, window, cx);
            }),
        });
        let fake_dir = std::env::var_os("SKYELAB_UPDATE_FAKE_DIR").map(std::path::PathBuf::from);
        updates::init(
            AppSettings::default_path(),
            updates::fetcher(
                std::env::var("SKYELAB_UPDATE_FAKE").ok(),
                fake_dir.clone(),
                cfg!(debug_assertions),
            ),
            cx,
        );
        updates::set_installer(
            updates::installer(
                std::env::var_os("SKYELAB_UPDATE_FAKE_APP").map(std::path::PathBuf::from),
                cfg!(debug_assertions),
                updates::downloader(fake_dir, cfg!(debug_assertions)),
            ),
            cx,
        );
        updates::set_agent_fetch(
            updates::agent_fetcher(
                std::env::var("SKYELAB_AGENT_LATEST_FAKE").ok(),
                cfg!(debug_assertions),
            ),
            cx,
        );
        // A window opened with none left (the dock, the menu): the same store, the accounts as on disk now. With no
        // window shown (macOS, or background mode), the windows the last session saved reopen as they were.
        let fresh = {
            let (path, backend) = (path.clone(), backend.clone());
            move |cx: &mut App| {
                let (path, backend) = (path.clone(), backend.clone());
                let (config, error) = load_accounts(path.as_deref());
                let home = dirs::home_dir().unwrap_or_default();
                if workspace::window_handles(cx).is_empty() {
                    let saved = AppSettings::default_path()
                        .and_then(|p| AppSettings::load(&p).ok())
                        .map(|s| s.saved_windows())
                        .unwrap_or_default();
                    if !saved.is_empty() {
                        let displays: Vec<_> = cx.displays().iter().map(|d| d.bounds()).collect();
                        let visible = cx.primary_display().map_or_else(
                            || Bounds::centered(None, size(px(1200.), px(800.)), cx),
                            |d| d.visible_bounds(),
                        );
                        let opened = workspace::restore_windows(
                            saved,
                            AppSettings::default_path(),
                            &displays,
                            visible,
                            move |_, window, cx| {
                                let (home, path) = (home.clone(), path.clone());
                                let (config, error) = (config.clone(), error.clone());
                                let backend = backend.clone();
                                workspace::Workspace::new(
                                    home, path, config, error, backend, window, cx,
                                )
                            },
                            cx,
                        );
                        if let Err(e) = opened {
                            eprintln!("failed to reopen the windows: {e:#}");
                        }
                        return;
                    }
                }
                // Cascaded from the active window when there is one, so the new one never lands exactly on it.
                let at = cx
                    .active_window()
                    .and_then(|w| w.update(cx, |_, window, _| window.bounds()).ok())
                    .map(window_layout::cascade)
                    .unwrap_or_else(|| Bounds::centered(None, size(px(1200.), px(800.)), cx));
                let opened = workspace::open_window(
                    at,
                    move |window, cx| {
                        workspace::Workspace::new(home, path, config, error, backend, window, cx)
                    },
                    cx,
                );
                if let Err(e) = opened {
                    eprintln!("failed to open a window: {e:#}");
                }
            }
        };
        let fresh: std::rc::Rc<dyn Fn(&mut App)> = std::rc::Rc::new(fresh);
        let on_menu = fresh.clone();
        cx.on_action(move |_: &workspace::NewWindow, cx| on_menu(cx));
        // A scheduled run that comes due with no window open opens one the same way.
        workspace::scheduled::set_opener(fresh.clone(), cx);
        cx.set_global(FreshWindow(fresh));
        let opened = workspace::restore_windows(
            saved,
            AppSettings::default_path(),
            &displays,
            visible,
            move |n, window, cx| {
                let (folder, path, config) = (folder.clone(), path.clone(), config.clone());
                let (error, backend) = (error.clone(), backend.clone());
                let mut ws =
                    workspace::Workspace::new(folder, path, config, error, backend, window, cx);
                // The store's open error shows once, in the first window.
                ws.store_error = store_error.clone().filter(|_| n == 0).map(Into::into);
                ws
            },
            cx,
        );
        if let Err(e) = opened {
            eprintln!("failed to open window: {e:#}");
            cx.quit();
        }
        if let Some(instance) = instance {
            show_on_second_launch(instance, cx);
        }
        verify_actions::dispatch_verify_actions(cx);
        cx.activate(true);
    });
}
