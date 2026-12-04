//! Add project on another machine (protocol 1.11), as T3 asks it: with another machine connected, the page first asks
//! which machine; this one opens the local page, another one a page whose path field lists that machine's folders
//! (`browse_folder`) and then asks which of *its* accounts (its R3 resources) the folder runs on. That machine checks
//! the device's scopes, binds the folder in its own accounts.toml and lists the project, which its shell stream then
//! brings into this sidebar. The native folder dialog is for this machine only.

use super::Workspace;
use crate::environment::{ConnState, Machines, RemoteEnv};
use crate::palette::{Entry, Kind, PageSpec, Search};
use crate::ui::SkyeIcon;
use gpui::{App, Context, Entity, SharedString, WeakEntity};
use skyelab_protocol::FolderListing;
use std::rc::Rc;

/// The machine's first DNS label: the name people gave it.
fn short_host(host: &str) -> &str {
    host.split('.').next().unwrap_or(host)
}

/// A row that says what is wrong, its "what to do" (after the first `: `) on the line under it so neither is cut.
fn note(text: impl Into<String>, query: &str, group: &'static str) -> Entry {
    let text = text.into();
    let (title, then) = match text.split_once(": ") {
        Some((title, then)) => (title.to_owned(), Some(then.to_owned())),
        None => (text, None),
    };
    let entry = Entry::new(title, Kind::Action("skyelab::Problem"), Rc::new(|_, _| {}))
        .icon(SkyeIcon::CircleAlert)
        .group(group)
        .browse(SharedString::from(query.to_owned()));
    match then {
        Some(then) => entry.subtitle(then),
        None => entry,
    }
}

impl Workspace {
    /// The machine step, or `None` when no other machine is connected (the local page opens straight away).
    pub(super) fn add_project_machines(&self, cx: &mut Context<Self>) -> Option<PageSpec> {
        let envs: Vec<Entity<RemoteEnv>> = self
            .env
            .linked
            .iter()
            .map(|l| l.env.clone())
            .filter(|e| e.read(cx).state == ConnState::Connected)
            .collect();
        if envs.is_empty() {
            return None;
        }
        let here = crate::workspace::thread::composer::machine_name()
            .unwrap_or_else(|| "This machine".into());
        let mut entries = vec![
            Entry::new(
                "This machine",
                Kind::Action("skyelab::Submenu"),
                Rc::new(|_, _| {}),
            )
            .title(here)
            .subtitle("This machine · pick a folder here")
            .icon(SkyeIcon::Monitor)
            .page(self.add_project_page(cx)),
        ];
        let ws = cx.entity().downgrade();
        for env in envs {
            let host = env.read(cx).host.clone();
            let name = short_host(&host).to_owned();
            entries.push(
                Entry::new(
                    format!("On {name}"),
                    Kind::Action("skyelab::Submenu"),
                    Rc::new(|_, _| {}),
                )
                .title(name.clone())
                .subtitle(format!("{host} · connected"))
                .icon(SkyeIcon::Monitor)
                .page(remote_page(ws.clone(), env, name)),
            );
        }
        Some(PageSpec::new("Add project on…", entries))
    }
}

/// The path field on `env`'s machine.
fn remote_page(ws: WeakEntity<Workspace>, env: Entity<RemoteEnv>, name: String) -> PageSpec {
    PageSpec::new(format!("Add project on {name}"), Vec::new())
        .placeholder(format!("Type a path on {name} (~/code/app)"))
        .search(folder_search(ws, env, name))
}

fn folder_search(ws: WeakEntity<Workspace>, env: Entity<RemoteEnv>, name: String) -> Search {
    Rc::new(move |query: String, cx: &mut App| {
        // Empty: that machine's home, as T3 starts its browse there.
        // As typed otherwise: a trailing space can be part of a folder's name.
        let typed = match query.trim().is_empty() {
            true => "~/".to_owned(),
            false => query.trim_start().to_owned(),
        };
        let pending = env.read(cx).client().browse_folder(typed.clone());
        let (ws, env, name) = (ws.clone(), env.clone(), name.clone());
        cx.spawn(async move |cx| {
            let listing = match pending.recv_async().await {
                Ok(l) => l,
                Err(skyelab_client::Error::Rpc(e)) => {
                    return vec![note(e.message, &query, "Can't browse")];
                }
                Err(e) => return vec![note(e.to_string(), &query, "Can't browse")],
            };
            cx.update(|cx| rows(&ws, &env, &name, &typed, listing, cx))
        })
    })
}

fn rows(
    ws: &WeakEntity<Workspace>,
    env: &Entity<RemoteEnv>,
    name: &str,
    typed: &str,
    listing: FolderListing,
    cx: &mut App,
) -> Vec<Entry> {
    let mut rows = Vec::new();
    if let Some(path) = listing.typed {
        let shown = typed.trim_end_matches(['/', '\\']);
        rows.push(
            Entry::new(
                format!("Add {shown}"),
                Kind::Action("skyelab::AddFolder"),
                Rc::new(|_, _| {}),
            )
            .icon(SkyeIcon::FolderPlus)
            .subtitle(format!("On {name} · choose its account next"))
            .group("Add")
            .page(bind_page(ws.clone(), env.clone(), path, cx)),
        );
    }
    rows.extend(listing.folders.into_iter().map(|f| {
        let subtitle = match &f.branch {
            Some(b) => format!("git · {b} · {}", f.path),
            None if f.git => format!("git · {}", f.path),
            None => f.path.clone(),
        };
        Entry::new(f.name, Kind::Project, Rc::new(|_, _| {}))
            .icon(match f.git {
                true => SkyeIcon::FolderGit2,
                false => SkyeIcon::Folder,
            })
            .subtitle(subtitle)
            .group("Folders")
            .browse(f.complete)
    }));
    rows
}

impl Workspace {
    /// That machine added `project`: it lists here at once and a new thread opens in it, as a local add selects its
    /// project, without waiting for the shell stream (which then updates the same row).
    pub(in crate::workspace) fn remote_project_added(
        &mut self,
        env: &Entity<RemoteEnv>,
        project: skyelab_protocol::Project,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let id = project.id;
        env.update(cx, |e, cx| {
            match e.projects.iter_mut().find(|p| p.id == id) {
                Some(p) => *p = project,
                None => e.projects.push(project),
            }
            e.project = Some(id);
            cx.notify();
        });
        // As a local add: the new project's threads must show, and New thread must not start in an older scope.
        self.scope.clear();
        self.env.remote_scope.clear();
        let host = env.read(cx).host.clone();
        self.new_thread_on(
            &crate::workspace::env_mode::NewThreadOn { host, id },
            window,
            cx,
        );
    }
}

/// "Which account does <folder> run on?": that machine's accounts as its resources list them. No "Leave unbound"
/// and no default: that machine refuses both.
fn bind_page(
    ws: WeakEntity<Workspace>,
    env: Entity<RemoteEnv>,
    path: String,
    cx: &mut App,
) -> PageSpec {
    let host = env.read(cx).host.clone();
    let machines = Machines::shared(cx);
    let accounts = machines
        .read(cx)
        .all()
        .find(|(h, _)| h.eq_ignore_ascii_case(&host))
        .map(|(_, r)| r.accounts.clone())
        .unwrap_or_default();
    let folder = path
        .rsplit(['/', '\\'])
        .find(|s| !s.is_empty())
        .unwrap_or(&path)
        .to_owned();
    let mut entries: Vec<Entry> = accounts
        .into_iter()
        .map(|a| {
            let (ws, env, path, id) = (ws.clone(), env.clone(), path.clone(), a.id.clone());
            let state = match a.signed_in {
                Some(false) => " · signed out",
                _ => "",
            };
            Entry::new(
                format!("Bind to {}", a.label),
                Kind::Action("skyelab::BindAccount"),
                Rc::new(move |window, cx| {
                    let pending = env
                        .read(cx)
                        .client()
                        .add_project(path.clone(), Some(id.clone()));
                    let (ws, env) = (ws.clone(), env.clone());
                    window
                        .spawn(cx, async move |cx| match pending.recv_async().await {
                            Ok(project) => {
                                let _ = ws.update_in(cx, |ws, window, cx| {
                                    ws.remote_project_added(&env, project, window, cx)
                                });
                            }
                            Err(e) => {
                                let e = match e {
                                    skyelab_client::Error::Rpc(e) => e.message,
                                    e => e.to_string(),
                                };
                                let _ = ws.update_in(cx, |ws, window, cx| {
                                    ws.say(format!("Couldn't add the project: {e}"), window, cx)
                                });
                            }
                        })
                        .detach();
                }),
            )
            .title(a.label)
            .subtitle(format!("{}{state} · on {}", a.provider, short_host(&host)))
            .icon(SkyeIcon::UserCheck)
        })
        .collect();
    if entries.is_empty() {
        entries.push(note(
            format!(
                "{} lists no accounts to this device: add one there, or allow this device to run threads there",
                short_host(&host)
            ),
            "",
            "Can't add",
        ));
    }
    PageSpec::new(format!("Which account does {folder} run on?"), entries)
        .highlight(crate::palette::Highlight::Nothing)
}
