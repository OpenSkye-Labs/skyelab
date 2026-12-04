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
    /// The whole typed path, when it names a folder there: what "Add" sends back to add. Ends with that machine's
    /// separator, so a name ending in a space survives; only an exact UTF-8 spelling is offered.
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
    /// What a client keeps of another machine's listing: at most [`MAX_FOLDERS`] entries, without control, bidi or
    /// zero-width characters. A path or completion that cleaning would change is dropped, not altered: it goes back
    /// to that machine, and an altered one could name a different folder there.
    pub fn bounded(self) -> Self {
        let exact = |s: &str| {
            (s.len() <= MAX_BROWSE_PATH && clean_to(s, MAX_BROWSE_PATH) == s).then(|| s.to_owned())
        };
        let mut dir = clean_to(&self.dir, MAX_BROWSE_PATH);
        // The limit is in bytes: cut at the last character boundary under it.
        let cut = (0..=MAX_BROWSE_PATH.min(dir.len()))
            .rev()
            .find(|&i| dir.is_char_boundary(i))
            .unwrap_or(0);
        dir.truncate(cut);
        Self {
            dir,
            typed: self.typed.as_deref().and_then(exact),
            folders: self
                .folders
                .into_iter()
                .filter_map(|f| {
                    Some(FolderEntry {
                        name: clean_to(&f.name, MAX_NAME),
                        path: exact(&f.path)?,
                        complete: exact(&f.complete)?,
                        git: f.git,
                        branch: f.branch.as_deref().map(|b| clean_to(b, MAX_NAME)),
                    })
                })
                .take(MAX_FOLDERS)
                .collect(),
        }
    }
}
