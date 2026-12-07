//! App preferences that aren't accounts: `settings.toml`, next to `accounts.toml`.

use crate::visual_replies::VisualReplySettings;
use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[path = "device_scope.rs"]
mod device_scope;
#[path = "app_settings_machines.rs"]
mod machines;
pub use device_scope::DeviceScope;

#[cfg(test)]
#[path = "device_scopes_test.rs"]
mod device_scopes_test;
#[cfg(test)]
#[path = "dictation_locales_test.rs"]
mod dictation_locales_test;
#[cfg(test)]
#[path = "send_shortcut_test.rs"]
mod send_shortcut_test;
#[cfg(test)]
#[path = "sidebar_views_test.rs"]
mod sidebar_views_test;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppSettings {
    /// Serve this machine to the user's own tailnet devices. Off unless the user turns it on.
    pub share_on_tailnet: bool,
    /// Older files' machines the user switched to; [`AppSettings::absorb_recent_environments`] moves them into
    /// `linked_environments` (there is no switching any more).
    pub recent_environments: Vec<String>,
    /// Saved machines (MagicDNS names): each connects at launch and lists its projects and threads in the one
    /// sidebar, in the order they were saved, unless it is in `disabled_environments`.
    pub linked_environments: Vec<String>,
    /// Saved machines turned off in Settings → Machines: kept (with their trusted node), not connected.
    pub disabled_environments: Vec<String>,
    /// MagicDNS name (lowercase) → the Tailscale node StableID it answered from when it was trusted. A name that
    /// later answers from another node (a reused device name in a shared tailnet) is refused until trusted again.
    pub environment_nodes: BTreeMap<String, String>,
    /// Devices allowed to use this machine while it is shared: a client install's key on one tailnet node.
    pub approved_devices: Vec<ApprovedDevice>,
    /// Older files' single window slot; read when `windows` is empty, cleared on the next save.
    pub window: Option<WindowLayout>,
    /// Every window open at the last save (frame, right panel, page), in the order they opened; all reopen at launch.
    pub windows: Vec<WindowLayout>,
    /// "Open in editor": the command to run, split on whitespace (no shell), the folder appended. Unset: `$VISUAL`,
    /// `$EDITOR`, then `code` or `zed` from PATH.
    pub editor: Option<String>,
    /// What new threads start with (Settings → Chat, Diffs & pull requests, Worktrees).
    pub threads: ThreadSettings,
    /// The Changes tab's view toggles.
    pub diff: DiffSettings,
    /// Settings → General: the update check.
    pub updates: crate::update::UpdateSettings,
    /// Settings → Appearance: theme, accent, density and text sizes.
    pub appearance: AppearanceSettings,
    /// Settings → General: missed runs and how many run at once.
    pub scheduled: ScheduledSettings,
    /// Settings → General: the terminal.
    pub terminal: TerminalSettings,
    /// The sidebar's saved views (T3's saved views), in the order they were saved.
    pub sidebar_views: Vec<SidebarView>,
    /// Settings → General → Advanced: debug mode at every launch (docs/debugging.md). Off unless turned on.
    pub developer_mode: bool,
    /// Settings → General: quit at once even while threads work or terminals run ("Don't ask again" on the quit
    /// dialog). Off: the dialog asks.
    pub quit_without_asking: bool,
    /// Settings → General: Quit while a thread works or waits closes the windows and keeps SkyeLab running in the
    /// background instead of asking. Off: the dialog asks.
    pub keep_running_in_background: bool,
    /// Settings → General: automatically resume local threads that were left running when SkyeLab restarted or
    /// crashed. On by default.
    pub resume_after_restart: bool,
    /// The first-run onboarding was finished or skipped, so it never opens by itself again.
    pub onboarded: bool,
    /// Opt-in product analytics: `None` until the user answers the one-time question, then their answer.
    pub analytics: Option<bool>,
    /// Settings → Chat → Visual replies: where an agent's page may load scripts, styles and fonts from.
    pub visual_replies: VisualReplySettings,
    /// Dictation languages (normalized locales, [`same_locale`]) the user allowed to go to Apple's servers because
    /// the Mac can't recognize them on the device. Empty: every server-side language asks first.
    pub dictation_server_locales: Vec<String>,
    /// Delegation across machines: links allowed in, machines delegated to.
    pub delegation: crate::delegation_settings::DelegationSettings,
    /// Apps outside SkyeLab the user connected (Settings → Connected apps).
    pub outside: crate::outside_clients::OutsideSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            share_on_tailnet: false,
            recent_environments: Vec::new(),
            linked_environments: Vec::new(),
            disabled_environments: Vec::new(),
            environment_nodes: BTreeMap::new(),
            approved_devices: Vec::new(),
            window: None,
            windows: Vec::new(),
            editor: None,
            threads: ThreadSettings::default(),
            diff: DiffSettings::default(),
            updates: crate::update::UpdateSettings::default(),
            appearance: AppearanceSettings::default(),
            scheduled: ScheduledSettings::default(),
            terminal: TerminalSettings::default(),
            sidebar_views: Vec::new(),
            developer_mode: false,
            quit_without_asking: false,
            keep_running_in_background: false,
            resume_after_restart: true,
            onboarded: false,
            analytics: None,
            visual_replies: VisualReplySettings::default(),
            dictation_server_locales: Vec::new(),
            delegation: Default::default(),
            outside: Default::default(),
        }
    }
}

/// Whether two locale ids name the same language: `en-US`, `en_US` and `EN-us` do.
pub fn same_locale(a: &str, b: &str) -> bool {
    normalize_locale(a) == normalize_locale(b)
}

/// A locale id as stored: trimmed, `_` as `-`, ASCII lowercase.
pub fn normalize_locale(locale: &str) -> String {
    locale.trim().replace('_', "-").to_ascii_lowercase()
}

/// A named sidebar filter: the scope's projects, by folder (a project's id changes if it is added again), and the
/// filter text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SidebarView {
    pub name: String,
    /// Empty: all projects.
    pub projects: Vec<PathBuf>,
    pub search: String,
}

/// Settings → General's terminal switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TerminalSettings {
    /// Ask before closing a terminal pane or tab whose shell is running a command (T3's terminal close confirmation).
    pub confirm_close: bool,
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            confirm_close: true,
        }
    }
}

/// Light, dark, or whatever the system shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorMode {
    #[default]
    System,
    Light,
    Dark,
}

/// Whether animations follow the OS Reduce Motion setting or stay reduced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MotionMode {
    #[default]
    System,
    Reduced,
}

/// Settings → Appearance. Names are the app's theme and accent keys; an unknown one falls back to the default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppearanceSettings {
    pub mode: ColorMode,
    /// The theme family (`skyelab`, `skye`, …).
    pub theme: String,
    /// An accent preset key; unset is the theme's own.
    pub accent: Option<String>,
    /// Tighter rows and cards.
    pub compact: bool,
    /// Motion preference: follow the system or reduce motion everywhere.
    pub motion: MotionMode,
    /// Interface text size in points.
    pub ui_font_size: u8,
    /// Code and terminal text size in points.
    pub code_font_size: u8,
}

impl AppearanceSettings {
    pub const UI_SIZES: std::ops::RangeInclusive<u8> = 12..=18;
    pub const CODE_SIZES: std::ops::RangeInclusive<u8> = 11..=18;

    /// The sizes clamped to what the UI offers, so a hand-edited file can't make text vanish.
    pub fn clamped(mut self) -> Self {
        self.ui_font_size = self
            .ui_font_size
            .clamp(*Self::UI_SIZES.start(), *Self::UI_SIZES.end());
        self.code_font_size = self
            .code_font_size
            .clamp(*Self::CODE_SIZES.start(), *Self::CODE_SIZES.end());
        self
    }
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            mode: ColorMode::System,
            theme: "skyelab".into(),
            accent: None,
            compact: false,
            motion: MotionMode::System,
            ui_font_size: 14,
            code_font_size: 13,
        }
    }
}

/// How the scheduler treats runs. The tasks themselves live in the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScheduledSettings {
    /// A run missed while SkyeLab wasn't running is skipped instead of run once at the next start.
    pub skip_missed: bool,
    /// Scheduled runs starting or working at once, app-wide; a due task waits for a free one.
    pub max_concurrent: u32,
}

impl Default for ScheduledSettings {
    fn default() -> Self {
        Self {
            skip_missed: false,
            max_concurrent: 2,
        }
    }
}

/// How the Changes tab draws a diff (T3's diff layout, word wrap and whitespace settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DiffSettings {
    /// Old and new side by side; off is one unified column.
    pub split: bool,
    /// Long lines wrap instead of being clipped.
    pub wrap: bool,
    /// Whitespace-only changes are hidden (`git diff -w`).
    pub ignore_whitespace: bool,
}

/// T3's defaults: unified, long lines wrapped (its `wordWrap` starts on), whitespace shown.
impl Default for DiffSettings {
    fn default() -> Self {
        Self {
            split: false,
            wrap: true,
            ignore_whitespace: false,
        }
    }
}

/// The defaults a new thread starts with. A thread's own pick (and a project's remembered model) still wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThreadSettings {
    /// After a thread's first reply, its account's agent writes a short title for it.
    pub generate_titles: bool,
    /// The Changes tab offers a generated commit message and PR title and body (written by the thread's own account's
    /// agent, only when asked).
    pub generate_git_text: bool,
    /// Labs: after a Claude turn, the empty composer shows Claude's predicted next prompt (`--prompt-suggestions`, one
    /// cached request a turn against the thread's own account). Off by default.
    pub suggest_next_prompt: bool,
    /// The permission mode (the agent layer's value: `default`, `plan`, `acceptEdits`); unset is Ask.
    pub permission_mode: Option<String>,
    pub claude_model: Option<String>,
    pub claude_effort: Option<String>,
    pub codex_model: Option<String>,
    pub codex_effort: Option<String>,
    pub cursor_model: Option<String>,
    pub antigravity_model: Option<String>,
    pub antigravity_effort: Option<String>,
    /// New threads start with "New worktree" on.
    pub new_worktree: bool,
    /// Minutes between background `git fetch`es of the shown thread's folder; 0 is off.
    pub fetch_minutes: u32,
    /// Settings → Chat: when Enter in the composer sends the prompt (T3's send shortcut). App-wide only.
    pub send_shortcut: SendShortcut,
    /// Settings → Chat: what a send does while a turn runs (T3's follow-up behavior). App-wide only.
    pub follow_up: FollowUp,
    /// Settings → Chat: the composer styles its Markdown live and has T3's list and code-block keys. App-wide only.
    pub rich_text_composer: bool,
    /// Project folder → its own new-thread defaults over these (Settings' "Applying settings for <project>").
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub projects: BTreeMap<PathBuf, crate::thread_defaults::ThreadDefaults>,
}

impl ThreadSettings {
    /// The default model and effort for `provider`'s new threads.
    pub fn model_for(&self, provider: crate::Provider) -> (Option<String>, Option<String>) {
        match provider {
            crate::Provider::Claude => (self.claude_model.clone(), self.claude_effort.clone()),
            crate::Provider::Codex => (self.codex_model.clone(), self.codex_effort.clone()),
            crate::Provider::Cursor => (self.cursor_model.clone(), None),
            crate::Provider::Antigravity => (
                self.antigravity_model.clone(),
                self.antigravity_effort.clone(),
            ),
        }
    }
}

impl Default for ThreadSettings {
    fn default() -> Self {
        Self {
            generate_titles: true,
            generate_git_text: true,
            suggest_next_prompt: false,
            permission_mode: None,
            claude_model: None,
            claude_effort: None,
            codex_model: None,
            codex_effort: None,
            cursor_model: None,
            antigravity_model: None,
            antigravity_effort: None,
            new_worktree: false,
            fetch_minutes: 5,
            send_shortcut: SendShortcut::Enter,
            follow_up: FollowUp::Steer,
            rich_text_composer: true,
            projects: BTreeMap::new(),
        }
    }
}

/// When Enter in the composer sends (T3's values). Cmd/Ctrl-Enter always sends; Shift-Enter never does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SendShortcut {
    /// Enter sends, Shift-Enter makes a new line.
    #[default]
    Enter,
    /// Enter sends a one-line prompt; once the prompt has a line break, Enter adds lines and only Cmd/Ctrl-Enter sends.
    ModEnterMultiline,
    /// Enter always makes a new line; only Cmd/Ctrl-Enter sends.
    ModEnter,
}

impl SendShortcut {
    /// Whether a plain Enter (no Shift, no Cmd/Ctrl) sends `prompt` rather than adding a line.
    pub fn enter_sends(self, prompt: &str) -> bool {
        match self {
            Self::Enter => true,
            Self::ModEnterMultiline => !prompt.contains(['\n', '\r']),
            Self::ModEnter => false,
        }
    }
}

/// What a send does while the agent works; Cmd/Ctrl-Enter does the other. T3's default is Steer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FollowUp {
    /// Hold it until the turn ends.
    Queue,
    /// Send it into the running turn (a provider that can't, and a slash command, still queue).
    #[default]
    Steer,
}

/// Where the main window was, how its right panel was set (logical points), and which page it showed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowLayout {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub right_panel_open: bool,
    pub right_panel_width: i32,
    /// The page the center showed: `thread:<id>`, `settings:<section>` or `welcome` (empty in older files).
    pub view: String,
    /// The window's terminal tabs, in tab order; they reopen with it (new shells, same layout and folders).
    pub terminals: Vec<crate::terminal_layout::SavedTerminalTab>,
}

/// One device the user allowed in the Remote tab.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ApprovedDevice {
    /// The node's Tailscale StableID.
    pub node_id: String,
    /// SHA-256 of the client's device key, hex. The key itself is never stored here.
    pub key_hash: String,
    /// The MagicDNS name and login it had when allowed, for the list.
    pub name: String,
    pub user: String,
    /// What it may do here (1.11). Absent in an older file: [`DeviceScope::defaults`], what it could do before.
    #[serde(default = "DeviceScope::defaults")]
    pub scopes: Vec<DeviceScope>,
}

impl AppSettings {
    pub fn default_path() -> Option<PathBuf> {
        crate::instance::config_file("settings.toml")
    }

    /// The windows to open at launch: the list, else an older file's single slot.
    pub fn saved_windows(&self) -> Vec<WindowLayout> {
        if self.windows.is_empty() {
            self.window.iter().cloned().collect()
        } else {
            self.windows.clone()
        }
    }

    /// The node `host` was trusted as, if any.
    pub fn environment_node(&self, host: &str) -> Option<&str> {
        self.environment_nodes
            .get(&host.trim().to_ascii_lowercase())
            .map(String::as_str)
    }

    pub fn trust_environment_node(&mut self, host: &str, node_id: &str) {
        self.environment_nodes
            .insert(host.trim().to_ascii_lowercase(), node_id.to_owned());
    }

    /// The user allowed dictation in `locale` to be recognized on Apple's servers.
    pub fn allows_server_dictation(&self, locale: &str) -> bool {
        self.dictation_server_locales
            .iter()
            .any(|l| same_locale(l, locale))
    }

    /// Remembers that dictation in `locale` may go to Apple's servers (once; a blank locale is never stored).
    pub fn allow_server_dictation(&mut self, locale: &str) {
        let locale = normalize_locale(locale);
        if !locale.is_empty() && !self.allows_server_dictation(&locale) {
            self.dictation_server_locales.push(locale);
        }
    }

    /// A missing file is the defaults.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    /// Load, change, save, under one process-wide lock, so two writers (recents, sharing, node pins) can't each
    /// save what they read before the other's write and drop it. A file that doesn't parse is left alone.
    pub fn update<T>(path: &Path, change: impl FnOnce(&mut Self) -> T) -> Result<(Self, T)> {
        static WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _held = WRITE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut settings = Self::load(path)?;
        let out = change(&mut settings);
        settings.save(path)?;
        Ok((settings, out))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = toml::to_string_pretty(self).context("serializing settings")?;
        crate::write_atomic(path, &text)
    }
}
