//! Folders and projects on the environment (protocol 1.11): what its Add project page needs from another machine.

use skyelab_protocol::{Call, FolderListing, Project, Reply};

use crate::{Client, Pending};

impl Client {
    /// The subfolders `path` (`~/code/ap`, `/srv/`) lists on the environment, bounded and cleaned. Needs this
    /// device's browse scope there (`not_permitted` otherwise). An environment older than 1.11 is never asked: it
    /// fails here with a `NotWired` error that says to update SkyeLab there.
    pub fn browse_folder(&self, path: impl Into<String>) -> Pending<FolderListing> {
        if let Some(refused) =
            self.older_than(skyelab_protocol::PROJECTS_SINCE_MINOR, "adding projects")
        {
            return refused;
        }
        self.call(Call::BrowseFolder { path: path.into() }, |r| match r {
            Reply::Folders(l) => Some(l.bounded()),
            _ => None,
        })
    }

    /// Adds the folder `path` on the environment as a project bound to its account `account_id` (an id from its
    /// resources; `None` only for a folder already bound there). That machine binds it in its own accounts.toml.
    /// Needs this device's add-projects scope there; an environment older than 1.11 is never asked.
    pub fn add_project(
        &self,
        path: impl Into<String>,
        account_id: Option<String>,
    ) -> Pending<Project> {
        if let Some(refused) =
            self.older_than(skyelab_protocol::PROJECTS_SINCE_MINOR, "adding projects")
        {
            return refused;
        }
        let call = Call::AddProject {
            path: path.into(),
            account_id,
        };
        self.call(call, |r| match r {
            Reply::ProjectAdded(p) => Some(*p),
            _ => None,
        })
    }
}
