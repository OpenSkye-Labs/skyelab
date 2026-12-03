//! The sidebar's project scope filter: this machine's projects and saved machines' projects join it or leave it.

use super::super::{ShowAllProjects, Workspace};
use gpui::{Action, Context, Window};

/// Adds the project to the sidebar's scope filter, or takes it out.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct ToggleProjectScope {
    pub id: i64,
}

/// Adds a saved machine's project to the sidebar's scope filter, or takes it out.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct ToggleRemoteScope {
    pub host: String,
    pub id: i64,
}

impl Workspace {
    /// The scope filter's check row: the project joins the filter, or leaves it.
    pub(in crate::workspace) fn toggle_project_scope(
        &mut self,
        a: &ToggleProjectScope,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.scope.iter().position(|&id| id == a.id) {
            Some(at) => {
                self.scope.remove(at);
            }
            None => self.scope.push(a.id),
        }
        // Narrowed to one project: the workspace (status bar, terminals, project actions) follows it.
        if let [id] = self.scope[..] {
            return self.select(id, cx);
        }
        self.refresh_sidebar(cx);
    }

    /// The scope filter's check row for a saved machine's project.
    pub(in crate::workspace) fn toggle_remote_scope(
        &mut self,
        a: &ToggleRemoteScope,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self
            .env
            .remote_scope
            .iter()
            .position(|(h, id)| *id == a.id && h.eq_ignore_ascii_case(&a.host));
        match at {
            Some(at) => {
                self.env.remote_scope.remove(at);
            }
            None => self.env.remote_scope.push((a.host.clone(), a.id)),
        }
        self.refresh_sidebar(cx);
    }

    pub(in crate::workspace) fn show_all_projects(
        &mut self,
        _: &ShowAllProjects,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.scope.clear();
        self.env.remote_scope.clear();
        self.refresh_sidebar(cx);
    }
}
