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
        self.reload_accounts(); // a binding made here since the last load decides too
        let id = match skyelab_core::remote_project::remote_binding(&self.config, &dir, account) {
            Ok(id) => id,
            Err(why) => {
                let _ = reply.send(Err(super::refused(why)));
                return;
            }
        };
        let bound =
            self.edit_accounts(|c| skyelab_core::onboarding::bind_project(c, &dir, &id), cx);
        if let Err(e) = bound {
            // The daemon cuts any path out of the text before it leaves this machine.
            let _ = reply.send(Err(super::refused(format!(
                "couldn't bind the folder: {e:#}"
            ))));
            return;
        }
        self.add_project_quietly(
            dir,
            move |added| {
                let answer = added
                    .map(|p| skyelab_protocol::Project {
                        id: p.id,
                        name: p.name,
                        path: p.path.to_string_lossy().into_owned(),
                        created_at: p.created_at,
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
