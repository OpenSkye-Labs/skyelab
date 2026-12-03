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
        let in_scope = |t: &&Thread| self.scope.is_empty() || self.scope.contains(&t.project_id);
        self.threads
            .iter()
            .filter(in_scope)
            .filter(matches)
            .partition(|t| t.archived_at.is_none())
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
