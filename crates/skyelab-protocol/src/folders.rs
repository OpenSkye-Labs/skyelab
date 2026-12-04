//! Browsing folders and adding projects on another machine (1.11). The serving machine lists and checks; a client
//! only shows what it got, bounded.

use serde::{Deserialize, Serialize};

use crate::resources::clean_to;

/// The minor version that added `browse_folder`, `add_project` and [`crate::ErrorCode::NotPermitted`].
pub const PROJECTS_SINCE_MINOR: u32 = 11;

/// The most subfolders one listing holds, as the local Add project page shows.
pub const MAX_FOLDERS: usize = 200;
/// The longest path `browse_folder` and `add_project` accept, in bytes, and the most of one a client keeps.
pub const MAX_BROWSE_PATH: usize = 4096;
/// The most of a folder name a client keeps.
const MAX_NAME: usize = 255;

/// The folder a typed path lists, and its subfolders.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderListing {
    /// The listed folder, as that machine resolves it (links followed).
    pub dir: String,
    /// The whole typed path, when it names a folder there: what "Add" adds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typed: Option<String>,
    /// Subfolders whose names start with the typed name, then those containing it; hidden ones only when the
    /// typed name starts with `.`.
    #[serde(default)]
    pub folders: Vec<FolderEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderEntry {
    pub name: String,
    pub path: String,
    /// What the path field becomes on Tab: the typed folder as typed, the name and that machine's separator.
    pub complete: String,
    /// A git checkout.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub git: bool,
    /// Its branch, when HEAD names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

impl FolderListing {
    /// What a client keeps of another machine's listing: at most [`MAX_FOLDERS`] entries, names and paths cut and
    /// without control, bidi or zero-width characters.
    pub fn bounded(self) -> Self {
        let path = |s: &str| clean_to(s, MAX_BROWSE_PATH);
        Self {
            dir: path(&self.dir),
            typed: self.typed.as_deref().map(path),
            folders: self
                .folders
                .into_iter()
                .take(MAX_FOLDERS)
                .map(|f| FolderEntry {
                    name: clean_to(&f.name, MAX_NAME),
                    path: path(&f.path),
                    complete: path(&f.complete),
                    git: f.git,
                    branch: f.branch.as_deref().map(|b| clean_to(b, MAX_NAME)),
                })
                .collect(),
        }
    }
}
