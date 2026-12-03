//! Saved machines in settings.toml: added, turned on or off, and forgotten.

use super::AppSettings;

impl AppSettings {
    /// Saves `host` as a machine (once; names compare case-insensitively, as DNS does) and turns it on. A blank name
    /// changes nothing.
    pub fn save_environment(&mut self, host: &str) {
        let host = host.trim();
        if host.is_empty() {
            return;
        }
        if !self.is_linked_environment(host) {
            self.linked_environments.push(host.to_owned());
        }
        self.disabled_environments
            .retain(|h| !h.eq_ignore_ascii_case(host));
    }

    /// Moves an older file's recent machines into the saved ones (on), once. Returns whether anything changed.
    pub fn absorb_recent_environments(&mut self) -> bool {
        let recents = std::mem::take(&mut self.recent_environments);
        let changed = !recents.is_empty();
        for host in recents {
            if !self.is_linked_environment(&host) {
                self.save_environment(&host);
            }
        }
        changed
    }

    pub fn is_linked_environment(&self, host: &str) -> bool {
        let host = host.trim();
        self.linked_environments
            .iter()
            .any(|h| h.eq_ignore_ascii_case(host))
    }

    /// Turns a saved machine on (it connects) or off (it stays saved, not connected). An unsaved name changes nothing.
    pub fn set_environment_enabled(&mut self, host: &str, on: bool) {
        let host = host.trim();
        if !self.is_linked_environment(host) {
            return;
        }
        self.disabled_environments
            .retain(|h| !h.eq_ignore_ascii_case(host));
        if !on {
            self.disabled_environments.push(host.to_owned());
        }
    }

    pub fn is_environment_enabled(&self, host: &str) -> bool {
        let host = host.trim();
        self.is_linked_environment(host)
            && !self
                .disabled_environments
                .iter()
                .any(|h| h.eq_ignore_ascii_case(host))
    }

    /// Drops `host` from the saved machines. Its trusted node stays, so connecting again still checks the same machine.
    pub fn forget_environment(&mut self, host: &str) {
        let host = host.trim();
        for list in [
            &mut self.recent_environments,
            &mut self.linked_environments,
            &mut self.disabled_environments,
        ] {
            list.retain(|h| !h.eq_ignore_ascii_case(host));
        }
        // Adding it again later must not quietly let agents delegate there again.
        self.set_delegation_target(host, false);
    }
}
