//! The composer's `#` menu: this project's threads, their linked pull requests and the repo's open pull requests,
//! picked as context chips; and the `@` menu's thread and project rows. Only a thread that ran on the composer's own
//! account, in a folder still bound to it, is ever offered or read: another account's thread stays out of this
//! account's prompt. The repo's pull requests are listed with that account's gh only (`account_gh_dir`).

use super::composer_context::ChipKind;
use super::composer_menu::{ContextPick, MenuItem, MenuKind};
use super::thread::ThreadView;
use crate::ui::ActiveTheme as _;
use gpui::{
    AppContext as _, Context, InteractiveElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _,
};
use skyelab_core::{AccountsConfig, terminal_context};
use skyelab_store::{Project, Thread};
use std::collections::HashMap;
use std::path::Path;

/// The folder whose binding decides `t`'s account: the project's for a worktree thread (its checkout sits outside
/// any binding), else the folder it ran in.
fn bound_folder<'a>(t: &'a Thread, project_path: &'a Path) -> &'a Path {
    match t.worktree_path {
        Some(_) => project_path,
        None => t.cwd.as_path(),
    }
}

/// Whether a chip in a prompt for `account` may carry `t`: it ran on `account`, and `account` may still run in its
/// folder.
pub(crate) fn may_reference(
    t: &Thread,
    account: &str,
    config: &AccountsConfig,
    project_path: &Path,
) -> bool {
    t.account_id == account
        && config
            .thread_account(bound_folder(t, project_path), Some(account))
            .is_ok()
}

/// "PR #7" from a GitHub pull request link, else the link itself.
fn pr_label(url: &str) -> String {
    let n: String = url
        .rsplit_once("/pull/")
        .map(|(_, n)| n.chars().take_while(char::is_ascii_digit).collect())
        .unwrap_or_default();
    if n.is_empty() {
        url.to_owned()
    } else {
        format!("PR #{n}")
    }
}

/// What a `#` thread row shows beside its title so same-titled threads differ, like the sidebar row: how long
/// ago it was updated, its worktree branch and its last reply as one plain line (the menu cuts it). Project and account are the same for
/// every row (only this project's threads of this account are offered), so they aren't repeated.
fn thread_detail(t: &Thread, reply: Option<&String>, now_ms: i64) -> String {
    let mut parts = vec![crate::ui::ago(now_ms, t.updated_at)];
    parts.extend(t.worktree_branch.clone());
    parts.extend(
        reply
            .map(|r| skyelab_agent::thread_list::preview_text(r))
            .filter(|p| !p.is_empty()),
    );
    parts.join(" · ")
}

/// The `#` rows: each thread `may_reference` allows (but `current`), most recently updated first, and after it the
/// pull request it links, if any. `replies` holds each thread's last reply (`Store::last_replies`).
pub(crate) fn context_items(
    threads: &[Thread],
    current: Option<i64>,
    account: &str,
    config: &AccountsConfig,
    project_path: &Path,
    replies: &HashMap<i64, String>,
    now_ms: i64,
) -> Vec<MenuItem> {
    let mut out = Vec::new();
    for t in threads
        .iter()
        .filter(|t| Some(t.id) != current && may_reference(t, account, config, project_path))
    {
        out.push(MenuItem {
            label: t.title.clone(),
            detail: thread_detail(t, replies.get(&t.id), now_ms),
            context: Some(ContextPick::Thread(t.id)),
            ..Default::default()
        });
        if let Some(url) = &t.pr_url {
            out.push(MenuItem {
                label: format!("{} · {}", pr_label(url), t.title),
                detail: "Pull request".into(),
                context: Some(ContextPick::Pr(t.id)),
                ..Default::default()
            });
        }
    }
    out
}

/// The `@` menu's thread rows (the `#` thread rows, marked as threads) and project rows: every other project
/// `account` may run in, inserting its folder as a mention.
pub(crate) fn at_rows(
    contexts: Vec<MenuItem>,
    projects: &[Project],
    current: i64,
    account: &str,
    config: &AccountsConfig,
) -> Vec<MenuItem> {
    let threads = contexts
        .into_iter()
        .filter(|i| matches!(i.context, Some(ContextPick::Thread(_))))
        .map(|i| MenuItem {
            detail: format!("Thread · {}", i.detail),
            ..i
        });
    let projects = projects
        .iter()
        .filter(|p| p.id != current && config.thread_account(&p.path, Some(account)).is_ok())
        .map(|p| {
            let path = p.path.to_string_lossy();
            MenuItem {
                label: p.name.clone(),
                detail: format!("Project · {path}"),
                insert: if path.contains(char::is_whitespace) {
                    format!("@\"{path}\" ")
                } else {
                    format!("@{path} ")
                },
                ..Default::default()
            }
        });
    threads.chain(projects).collect()
}

/// The pull requests `account`'s own `#` rows already offer (`context_items`): those linked to a thread it may
/// reference. A PR linked only to another account's thread stays a repo row.
pub(crate) fn linked_prs(
    threads: &[Thread],
    account: &str,
    config: &AccountsConfig,
    project_path: &Path,
) -> Vec<String> {
    (threads.iter())
        .filter(|t| may_reference(t, account, config, project_path))
        .filter_map(|t| t.pr_url.clone())
        .collect()
}

/// A repo pull request chip's label, `owner/repo#N` (GitHub's own reference), so it reads apart from a thread's
/// `PR #N`: it has no thread, and a click shows its link.
fn repo_pr_label(url: &str, number: u64) -> String {
    let repo = url
        .strip_prefix("https://github.com/")
        .and_then(|r| r.split_once("/pull/"));
    match repo {
        Some((repo, _)) => format!("{repo}#{number}"),
        None => format!("PR #{number}"),
    }
}

/// The `#` rows for the repo's open pull requests as `account`'s gh listed them, but those a thread already links
/// (`linked`). The label is gh's number and title; only the number and link go in the chip, since the title is the
/// PR author's text.
pub(crate) fn repo_pr_items(
    rows: &[skyelab_git::PrRow],
    linked: &[String],
    account: &str,
) -> Vec<MenuItem> {
    rows.iter()
        // gh's JSON is untrusted: a github.com link only, as the Pull requests page opens.
        .filter(|r| {
            crate::workspace::gh_pages::browser_url(&r.url).is_some() && !linked.contains(&r.url)
        })
        .map(|r| MenuItem {
            label: format!("PR #{} · {}", r.number, r.title),
            detail: format!("Pull request · {}", r.author),
            context: Some(ContextPick::RepoPr {
                number: r.number,
                url: r.url.clone(),
                account: account.to_owned(),
            }),
            ..Default::default()
        })
        .collect()
}

/// The `#` rows for the repo's open pull requests (those matching `query`, when it isn't empty), listed with
/// `account`'s own gh. The account check (`check_use` and its GitHub login) comes before any git or gh runs in `path`.
pub(crate) fn read_repo_prs(
    config: &AccountsConfig,
    path: &Path,
    account: &str,
    gh: &Path,
    linked: &[String],
    query: &str,
) -> anyhow::Result<Vec<MenuItem>> {
    let gh_dir = crate::workspace::gh_account::account_gh_dir(config, path, account)?;
    let repo = skyelab_git::repo_slug(path)?;
    let github = skyelab_git::GitHub {
        gh,
        config_dir: &gh_dir,
    };
    let rows = match query.trim() {
        "" => skyelab_git::list_prs(&github, &repo, skyelab_git::PrFilter::All)?,
        q => skyelab_git::search_prs(&github, &repo, q)?,
    };
    Ok(repo_pr_items(&rows, linked, account))
}

/// A sidebar thread row being dragged: a composer takes it as a thread chip (`add_context_pick` checks it).
#[derive(Clone)]
pub(in crate::workspace) struct DraggedThread {
    pub id: i64,
    pub title: String,
}

/// A sidebar row (`thread-<id>`) made draggable onto a composer; any other row as it is.
pub(in crate::workspace) fn draggable_thread(
    row: gpui::Stateful<gpui::Div>,
    id: &str,
    title: &str,
) -> gpui::Stateful<gpui::Div> {
    match id.strip_prefix("thread-").and_then(|n| n.parse().ok()) {
        Some(id) => row.on_drag(
            DraggedThread {
                id,
                title: title.to_owned(),
            },
            |d, _, _, cx| cx.new(|_| crate::workspace::files::DragChip(d.title.clone())),
        ),
        None => row,
    }
}

impl ThreadView {
    /// The composer card takes a sidebar thread dropped on it as a thread chip, as the `#` menu adds it.
    pub(super) fn take_thread_drops(
        &self,
        card: gpui::Stateful<gpui::Div>,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        card.drag_over::<DraggedThread>(|style, _, _, cx| style.border_color(cx.theme().ring))
            .on_drop(cx.listener(|this, d: &DraggedThread, window, cx| {
                this.add_context_pick(ContextPick::Thread(d.id), cx);
                this.focus_prompt(window, cx);
            }))
    }

    /// The `#` rows for this composer (`MenuKind::Context`), or the `@` menu's thread and project rows
    /// (`MenuKind::Files`), read off the UI thread. Unbound or another kind: none.
    pub(super) fn context_menu_items(
        &self,
        kind: MenuKind,
    ) -> impl FnOnce() -> Vec<MenuItem> + Send + 'static {
        let (store, config, project, current) = (
            self.backend.store.clone(),
            self.config.clone(),
            self.project_id,
            self.thread.as_ref().map(|t| t.id),
        );
        let account = self
            .composer_account()
            .map(|a| a.id)
            .filter(|_| matches!(kind, MenuKind::Context | MenuKind::Files));
        move || {
            let read = || {
                let Some(account) = account else {
                    return anyhow::Ok(Vec::new());
                };
                let s = super::lock(&store)?;
                let Some(p) = s.project(project)? else {
                    return Ok(Vec::new());
                };
                let threads = s.list_threads(project)?;
                let replies = s.last_replies(Some(project))?;
                let now = crate::ui::now_ms();
                let rows =
                    context_items(&threads, current, &account, &config, &p.path, &replies, now);
                Ok(match kind {
                    MenuKind::Files => {
                        at_rows(rows, &s.list_projects()?, project, &account, &config)
                    }
                    _ => rows,
                })
            };
            read().unwrap_or_default()
        }
    }

    /// The repo's open pull requests, read with the composer's account's gh once the `#` rows are in, and added to
    /// the menu if it is still open. No GitHub remote, no login or a failed read: nothing.
    pub(super) fn load_repo_prs(&mut self, cx: &mut Context<Self>) {
        let read = self.repo_pr_read(String::new(), None, cx);
        // Held by the menu that asked: closing or reopening it drops the read, so a late one fills no other menu.
        if let Some(menu) = self.composer.menu.as_mut() {
            menu._prs = read;
        }
    }

    /// A read of the repo's open pull requests matching `query` (all of them when empty) with the composer's
    /// account's gh, after `delay`, whose rows join the open `#` menu's (once each). `None`: no account or menu.
    pub(super) fn repo_pr_read(
        &self,
        query: String,
        delay: Option<std::time::Duration>,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Task<()>> {
        let account = self.composer_account().map(|a| a.id)?;
        self.composer.menu.as_ref()?;
        let listed_by = account.clone();
        let (store, project) = (self.backend.store.clone(), self.project_id);
        let accounts_file = cx
            .try_global::<crate::workspace::AccountsFile>()
            .map(|f| f.0.clone());
        let config = crate::workspace::accounts_now(accounts_file.as_deref(), &self.config);
        let gh = crate::workspace::gh_bin(cx);
        let read = move || {
            let (path, linked) = {
                let s = super::lock(&store)?;
                let p = s
                    .project(project)?
                    .ok_or_else(|| anyhow::anyhow!("no project"))?;
                let linked = linked_prs(&s.list_threads(project)?, &account, &config, &p.path);
                (p.path, linked)
            };
            let found_for = (!query.is_empty()).then(|| query.to_lowercase());
            let mut items = read_repo_prs(&config, &path, &account, &gh, &linked, &query)?;
            for i in &mut items {
                i.found_for.clone_from(&found_for);
            }
            anyhow::Ok(items)
        };
        Some(cx.spawn(async move |this, cx| {
            if let Some(delay) = delay {
                cx.background_executor().timer(delay).await; // typing on drops this read before gh runs
            }
            let Ok(items) = cx.background_spawn(async move { read() }).await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                // The composer's account changed since: these rows were listed under another one.
                if this.composer_account().map(|a| a.id).as_deref() != Some(listed_by.as_str()) {
                    return;
                }
                let Some(menu) =
                    (this.composer.menu.as_ref()).filter(|m| m.kind == MenuKind::Context)
                else {
                    return;
                };
                let mut all = menu.items.as_deref().cloned().unwrap_or_default();
                let url = |i: &MenuItem| match &i.context {
                    Some(ContextPick::RepoPr { url, .. }) => Some(url.clone()),
                    _ => None,
                };
                // One row per PR: a search hit already listed keeps its row, now matching this query too.
                for item in items {
                    match (all.iter_mut()).find(|h| url(h).is_some_and(|u| url(&item) == Some(u))) {
                        Some(held) if item.found_for.is_some() => held.found_for = item.found_for,
                        Some(_) => {}
                        None => all.push(item),
                    }
                }
                this.set_menu_items(MenuKind::Context, std::sync::Arc::new(all), cx);
            });
        }))
    }

    /// Reads the picked thread (checked again: it may have moved since the menu opened) and adds its chip.
    pub(super) fn add_context_pick(&mut self, pick: ContextPick, cx: &mut Context<Self>) {
        let id = match &pick {
            ContextPick::Thread(id) | ContextPick::Pr(id) => Some(*id),
            ContextPick::RepoPr { .. } => None,
        };
        let (store, config, project) = (
            self.backend.store.clone(),
            self.config.clone(),
            self.project_id,
        );
        let Some(account) = self.composer_account().map(|a| a.id) else {
            return;
        };
        let read = cx.background_spawn(async move {
            let s = super::lock(&store)?;
            if let ContextPick::RepoPr {
                number,
                url,
                account: listed_by,
            } = pick
            {
                // Listed by another account's gh: never attached under this one.
                if listed_by != account {
                    return Ok(None);
                }
                // Bound to the project's folder: `push_context` checks this account may still run there.
                let Some(p) = s.project(project)? else {
                    return Ok(None);
                };
                let text = format!("URL: {url}");
                let bound = Some((account, p.path));
                return Ok(Some((
                    ChipKind::PullRequest,
                    repo_pr_label(&url, number),
                    text,
                    bound,
                )));
            }
            let Some(id) = id else {
                return Ok(None);
            };
            let (Some(t), Some(p)) = (s.listed_thread(id)?, s.project(project)?) else {
                return anyhow::Ok(None);
            };
            if t.project_id != project || !may_reference(&t, &account, &config, &p.path) {
                return Ok(None);
            }
            let bound = Some((account, bound_folder(&t, &p.path).to_path_buf()));
            Ok(Some(match pick {
                ContextPick::Thread(_) => {
                    let reply = s.last_reply(t.id, terminal_context::MAX_REPLY_CHARS + 1)?;
                    let text = terminal_context::thread_summary(&t.title, reply.as_deref());
                    (ChipKind::Thread, t.title, text, bound)
                }
                ContextPick::Pr(_) => {
                    let Some(url) = t.pr_url else {
                        return Ok(None);
                    };
                    let text = terminal_context::pr_summary(&url, &t.title);
                    (ChipKind::PullRequest, pr_label(&url), text, bound)
                }
                ContextPick::RepoPr { .. } => return Ok(None),
            }))
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Some((kind, label, text, bound))) = read.await {
                // `push_context` checks `bound` again: a rebind may have landed during the read.
                let _ = this.update(cx, |this, cx| {
                    if this.push_context(kind, SharedString::from(label), text, bound, cx)
                        && let Some(chip) = this.composer.contexts.last_mut()
                    {
                        chip.thread = id;
                    }
                });
            }
        })
        .detach();
    }
}
