//! Another device's `add_project` (1.11), run here through the same binding and store path as the local Add project
//! page, and the Sharing page's scope checkboxes.

use super::Workspace;
use crate::remote::SetDeviceScope;
use gpui::{Context, Window};

impl Workspace {
    pub(in crate::workspace) fn set_device_scope(
        &mut self,
        a: &SetDeviceScope,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(remote) = self.sharing() {
            remote.update(cx, |r, cx| r.set_scope(a, cx));
        }
    }
}

impl Workspace {
    /// Binds `dir` (an existing folder, links followed) in this machine's accounts.toml exactly as the local Add
    /// project page does (`bind_project` through `edit_accounts`), then stores and lists it, and answers with the
    /// project. The account rules are `remote_binding`'s: no default, no unknown id, no rebinding.
    pub(in crate::workspace) fn remote_add_project(
        &mut self,
        dir: std::path::PathBuf,
        account: Option<&str>,
        reply: crate::remote::Reply<skyelab_protocol::Project>,
        cx: &mut Context<Self>,
    ) {
        // The daemon resolved `dir`; a link swapped in since would move the binding somewhere it never checked.
        if std::fs::canonicalize(&dir).ok().as_deref() != Some(dir.as_path()) {
            let _ = reply.send(Err(super::refused("that folder changed on this machine")));
            return;
        }
        // Decided on accounts.toml as `edit_accounts` reads it, so a binding written meanwhile can't be overridden.
        let mut refused: Option<&'static str> = None;
        let bound = self.edit_accounts(
            |c| {
                let id = skyelab_core::remote_project::remote_binding(c, &dir, account).map_err(
                    |why| {
                        refused = Some(why);
                        anyhow::anyhow!(why)
                    },
                )?;
                skyelab_core::onboarding::bind_project(c, &dir, &id)
            },
            cx,
        );
        if let Err(e) = bound {
            // Its detail can quote this machine's folders or accounts.toml: it stays in this machine's log.
            eprintln!("skyelab: a remote add project wasn't bound: {e:#}");
            let why = refused.unwrap_or(
                "couldn't bind the folder: it is bound elsewhere, or accounts.toml can't be read or written here",
            );
            let _ = reply.send(Err(super::refused(why)));
            return;
        }
        // As the daemon lists it (1.10): the provider of the account the folder now runs on.
        let provider = (self.config.default_for(&dir)).map(|a| a.provider.label().to_lowercase());
        self.add_project_quietly(
            dir,
            move |added| {
                let answer = added
                    .map(|p| skyelab_protocol::Project {
                        account_id: None,
                        provider,
                        id: p.id,
                        name: p.name,
                        path: p.path.to_string_lossy().into_owned(),
                        created_at: p.created_at,
                        scripts: Vec::new(),
                    })
                    .map_err(|e| {
                        eprintln!("skyelab: a remote add project failed: {e:#}");
                        crate::remote::internal("couldn't store the project")
                    });
                let _ = reply.send(answer);
            },
            cx,
        );
    }
}

#[cfg(all(test, unix))] // the rig's gh is a shell script
#[path = "remote_add_project_test.rs"]
mod tests;
