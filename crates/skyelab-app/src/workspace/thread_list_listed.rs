//! Which threads the sidebar lists: the scope and the search filter.

use super::Workspace;
use skyelab_store::Thread;

impl Workspace {
    /// The listed threads (in the scope, matching the filter) as (not archived, archived), newest first.
    pub(in crate::workspace) fn listed_threads(&self) -> (Vec<&Thread>, Vec<&Thread>) {
        // A title is checked live (rows change after a search ran); message matches come from the last search,
        // which reruns whenever the thread list reloads.
        let matches = |t: &&Thread| match &self.thread_search {
            None => true,
            Some((q, hits)) => {
                // The store's rules (a short word starts a word, #79); a query of only quotes matches nothing.
                skyelab_store::title_matches(&t.title, q)
                    || hits.as_ref().is_some_and(|hits| hits.contains_key(&t.id))
            }
        };
        let in_scope = |t: &&Thread| !self.scoped() || self.scope.contains(&t.project_id);
        self.threads
            .iter()
            .filter(in_scope)
            .filter(matches)
            .partition(|t| t.archived_at.is_none())
    }

    /// The list is narrowed to some projects, of this machine or a saved one.
    pub(in crate::workspace) fn scoped(&self) -> bool {
        !self.scope.is_empty() || !self.env.remote_scope.is_empty()
    }

    /// Whether a saved machine's thread lists: in the scope, matching the filter.
    // shortcut: a remote row matches on its title and last reply, client-side over the rows that machine listed; a
    // protocol search call running the store's full-text search there would also match older messages.
    pub(in crate::workspace) fn lists_remote(
        &self,
        host: &str,
        t: &skyelab_client::Thread,
    ) -> bool {
        let in_scope = !self.scoped()
            || self
                .env
                .remote_scope
                .iter()
                .any(|(h, id)| *id == t.project_id && h.eq_ignore_ascii_case(host));
        let matches = match &self.thread_search {
            None => true,
            Some((q, _)) => {
                skyelab_store::title_matches(&t.title, q)
                    || t.preview
                        .as_deref()
                        .is_some_and(|p| skyelab_store::title_matches(p, q))
            }
        };
        in_scope && matches
    }

    /// Every listed thread (archived ones while shown) runs on one account, so rows on their folder's account leave it
    /// out.
    pub(in crate::workspace) fn lists_one_account(&self) -> bool {
        let (listed, archived) = self.listed_threads();
        let shown = archived.into_iter().filter(|_| self.show_archived);
        let mut ids = listed.into_iter().chain(shown).map(|t| &t.account_id);
        ids.next().is_some_and(|first| ids.all(|id| id == first))
    }

    /// Every listed thread (archived ones while shown) is in one project, so rows leave its name out; their
    /// accessible names keep it (#262).
    pub(in crate::workspace) fn lists_one_project(&self) -> bool {
        let (listed, archived) = self.listed_threads();
        let shown = archived.into_iter().filter(|_| self.show_archived);
        let mut ids = listed.into_iter().chain(shown).map(|t| t.project_id);
        ids.next().is_some_and(|first| ids.all(|id| id == first))
    }
}
