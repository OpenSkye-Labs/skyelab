//! Where a terminal another device opens here starts, and with what (1.13). The device names a project, a thread
//! and a script by id; this machine picks the folder, the account and the env, exactly as its own terminals and
//! Run do (`skyelab_core::terminal_env`), and never takes a path from the device.

use std::path::{Path, PathBuf};

use skyelab_protocol::{ErrorCode, RpcError};
use skyelab_terminal::SpawnOptions;

use super::{Agents, StoreBackend, internal};

/// What a terminal starts with: its shell's options, and a script's command typed into it once it runs.
pub struct TerminalSpec {
    pub options: SpawnOptions,
    pub typed: Option<String>,
}

fn not_found(what: &str) -> RpcError {
    RpcError::new(
        ErrorCode::NotFound,
        format!("no such {what} on this machine"),
    )
}

fn refused(message: &str) -> RpcError {
    RpcError::new(ErrorCode::NotPermitted, message)
}

fn text(p: &Path) -> Result<String, RpcError> {
    p.to_str()
        .map(str::to_owned)
        .ok_or_else(|| internal("that folder's name isn't UTF-8 here"))
}

impl<A: Agents> StoreBackend<A> {
    /// A project's own folder must be one other devices may reach here (`folders::Reach`); a thread's folder is the
    /// one its row records (its worktree, which SkyeLab made, may sit in a hidden folder of the project). Either
    /// must be bound to an account here, and a thread's to its own account: never a default one.
    pub(super) fn terminal_spec_here(
        &self,
        project_id: i64,
        thread_id: Option<i64>,
        script_id: Option<i64>,
    ) -> Result<TerminalSpec, RpcError> {
        let (projects, thread, scripts) = self.with_store(|s| {
            Ok((
                s.list_projects()?,
                thread_id.map(|t| s.thread(t)).transpose()?.flatten(),
                s.project_scripts(project_id)?,
            ))
        })?;
        let project = projects
            .into_iter()
            .find(|p| p.id == project_id)
            .ok_or_else(|| not_found("project"))?;
        let real = |p: &Path| -> Result<PathBuf, RpcError> {
            std::fs::canonicalize(p)
                .ok()
                .filter(|d| d.is_dir())
                .ok_or_else(|| not_found("folder"))
        };
        let config = self.accounts();
        // The project's own folder must be reachable, for a thread's terminal too (a scratch project in SkyeLab's
        // data is refused either way).
        let root = real(&project.path)?;
        let reach = self.reach()?;
        if !reach.reachable(&root) {
            return Err(refused(
                "another device can't open a terminal in that folder here: it is hidden, or holds this \
                 machine's own settings or accounts",
            ));
        }
        let (cwd, account) = match (thread_id, thread) {
            (None, _) => (root.clone(), None),
            (Some(_), Some(t)) if t.project_id == project_id => {
                let dir = real(t.worktree_path.as_deref().unwrap_or(&t.cwd))?;
                // Its project's folder or a folder in it (SkyeLab's worktrees are `<project>/.skyelab/worktrees`),
                // never one elsewhere, and never a denied one.
                if !dir.starts_with(&root) || reach.denied(&dir) {
                    return Err(refused(
                        "that thread's folder is outside its project here: open it on that machine",
                    ));
                }
                (dir, Some(t.account_id))
            }
            (Some(_), _) => return Err(not_found("thread in that project")),
        };
        let bound = config.resolve(&cwd).map(|a| a.id.clone());
        match (&bound, &account) {
            (None, _) => {
                return Err(refused(
                    "that folder isn't bound to an account on this machine: bind it there first",
                ));
            }
            (Some(b), Some(a)) if b != a => {
                return Err(refused(
                    "that thread's folder runs on another account here now: open it on that machine",
                ));
            }
            _ => {}
        }
        let unbound = skyelab_core::terminal_env::unbound_root().map_err(|e| {
            eprintln!("skyelab-daemon: no terminal env: {e:#}");
            internal("couldn't set up the terminal's account here")
        })?;
        let mut env =
            skyelab_core::terminal_env::terminal_env(&config, &cwd, &unbound).map_err(|e| {
                eprintln!("skyelab-daemon: no terminal env: {e:#}");
                internal("couldn't set up the terminal's account here")
            })?;
        let typed = match script_id {
            None => None,
            Some(id) => {
                let script = scripts
                    .into_iter()
                    .find(|s| s.id == id)
                    .ok_or_else(|| not_found("script in that project"))?;
                env.insert("SKYELAB_PROJECT_ROOT".into(), text(&root)?);
                if cwd != root {
                    env.insert("SKYELAB_WORKTREE_PATH".into(), text(&cwd)?);
                }
                let typed =
                    skyelab_core::terminal_env::typed_script(&script.command).map_err(|_| {
                        RpcError::new(ErrorCode::BadRequest, "that script has no command")
                    })?;
                Some(typed)
            }
        };
        let options = SpawnOptions {
            cwd,
            command: None,
            env,
            cols: 80,
            lines: 24,
        };
        Ok(TerminalSpec { options, typed })
    }
}
