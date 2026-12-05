//! What an approved device may do on this machine (protocol 1.11), stored with its approval in `settings.toml`.

use serde::{Deserialize, Serialize};

/// One power an approved device has on this machine, checked by the daemon on every call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceScope {
    /// List, read and run threads: every call from before 1.11.
    OperateThreads,
    /// List folders here (`browse_folder`).
    BrowseFolders,
    /// Add a folder here as a project, bound to one of this machine's accounts (`add_project`).
    AddProjects,
    /// Open terminals here (stored now; remote terminals check it).
    Terminal,
    /// Written by a newer version: grants nothing here.
    #[serde(other)]
    Unknown,
}

impl DeviceScope {
    /// Every scope a person can grant, in the order Settings lists them.
    pub const ALL: [DeviceScope; 4] = [
        DeviceScope::OperateThreads,
        DeviceScope::BrowseFolders,
        DeviceScope::AddProjects,
        DeviceScope::Terminal,
    ];

    /// What an approval without scopes gets (older files, a new Allow): running threads, as before 1.11. Browsing
    /// and adding projects are turned on per device.
    pub fn defaults() -> Vec<DeviceScope> {
        vec![DeviceScope::OperateThreads]
    }

    /// Its name in Settings → Sharing & access, and in a refusal.
    pub fn label(self) -> &'static str {
        match self {
            DeviceScope::OperateThreads => "Run threads",
            DeviceScope::BrowseFolders => "Browse folders",
            DeviceScope::AddProjects => "Add projects",
            DeviceScope::Terminal => "Terminal",
            DeviceScope::Unknown => "Unknown",
        }
    }

    /// What it lets the device do, one line under its checkbox in Settings → Sharing & access.
    pub fn hint(self) -> &'static str {
        match self {
            DeviceScope::OperateThreads => {
                "List, read and run threads here, under each folder's bound account."
            }
            DeviceScope::BrowseFolders => {
                "See this machine's folders and read their files and changes."
            }
            DeviceScope::AddProjects => {
                "Add a folder here as a project. Picking the folder needs Browse folders."
            }
            DeviceScope::Terminal => "Open shells here that run any command as you.",
            DeviceScope::Unknown => "",
        }
    }
}
