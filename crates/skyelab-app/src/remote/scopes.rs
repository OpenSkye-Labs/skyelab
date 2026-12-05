//! What each allowed device may do here (1.11). Settings changes them; the daemon reads them at every call. Granting
//! is saved first and applied only once saved; taking away applies first, so it holds even if saving fails.

use super::Remote;
use gpui::{Action, Context};
use skyelab_core::{ApprovedDevice, DeviceScope};
use skyelab_daemon::{Approval, Daemon};

/// A scope checkbox under an allowed device.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct SetDeviceScope {
    pub node_id: String,
    pub key_hash: String,
    pub scope: DeviceScope,
    pub on: bool,
}

fn approval(d: &ApprovedDevice) -> Approval {
    Approval {
        node_id: d.node_id.clone(),
        key_hash: d.key_hash.clone(),
    }
}

/// Each device's scopes, as the daemon takes them.
pub(super) fn of(devices: &[ApprovedDevice]) -> Vec<(Approval, Vec<DeviceScope>)> {
    devices
        .iter()
        .map(|d| (approval(d), d.scopes.clone()))
        .collect()
}

/// Scopes first, so a device just approved never runs a call under the defaults it doesn't have.
pub(super) fn apply(daemon: &Daemon, devices: &[ApprovedDevice]) {
    daemon.set_scopes(of(devices));
    daemon.set_approved(super::approvals(devices));
}

/// Takes the scopes turned off (and not saved yet) out of `devices`.
pub(super) fn strip(devices: &mut [ApprovedDevice], offs: &[(Approval, DeviceScope)]) {
    for d in devices {
        let a = approval(d);
        d.scopes
            .retain(|s| !offs.iter().any(|(o, off)| *o == a && off == s));
    }
}

fn on_device<'a>(
    list: &'a mut [ApprovedDevice],
    node_id: &str,
    key_hash: &str,
) -> Option<&'a mut ApprovedDevice> {
    list.iter_mut()
        .find(|d| d.node_id == node_id && d.key_hash == key_hash)
}

impl Remote {
    pub fn set_scope(&mut self, a: &SetDeviceScope, cx: &mut Context<Self>) {
        let (node, key, scope) = (a.node_id.as_str(), a.key_hash.as_str(), a.scope);
        let Some(device) = on_device(&mut self.approved, node, key) else {
            return; // revoked meanwhile
        };
        let approval = Approval {
            node_id: node.to_owned(),
            key_hash: key.to_owned(),
        };
        if a.on {
            // Out of the unsaved offs for this save only: if it fails, the off stands for every later save.
            let pending = self.unsaved_scope_offs.clone();
            self.unsaved_scope_offs
                .retain(|(o, s)| !(*o == approval && *s == scope));
            let saved = self.save_approved(|list| {
                if let Some(d) = on_device(list, node, key)
                    && !d.scopes.contains(&scope)
                {
                    d.scopes.push(scope);
                    d.scopes.sort();
                }
            });
            if saved {
                self.apply_approved(cx);
            } else {
                self.unsaved_scope_offs = pending;
            }
        } else {
            device.scopes.retain(|s| *s != scope);
            self.apply_approved(cx);
            if !self.unsaved_scope_offs.contains(&(approval.clone(), scope)) {
                self.unsaved_scope_offs.push((approval, scope));
            }
            self.save_approved(|_| {}); // the unsaved off is stripped from what is written
        }
        cx.notify();
    }
}

/// The device's scopes as checkboxes under its name, each with what it allows beside it (#286). Each click dispatches
/// [`SetDeviceScope`] to the Workspace, which owns the sharing.
pub(super) fn checkboxes(d: &ApprovedDevice, theme: &crate::ui::Theme) -> impl gpui::IntoElement {
    use gpui::{InteractiveElement as _, ParentElement as _, Styled as _};
    crate::ui::v_flex()
        .gap_1()
        .pt_1()
        .children(DeviceScope::ALL.map(|scope| {
            let (node_id, key_hash) = (d.node_id.clone(), d.key_hash.clone());
            let hint = format!("scope-hint-{}-{scope:?}", d.node_id);
            crate::ui::h_flex()
                .flex_wrap()
                .gap_x_2()
                .child(
                    crate::ui::Checkbox::new(gpui::SharedString::from(format!(
                        "scope-{}-{}-{scope:?}",
                        d.node_id, d.key_hash
                    )))
                    .xsmall()
                    .checked(d.scopes.contains(&scope))
                    .label(scope.label())
                    .accessibility_label(format!("{}: {}", d.name, scope.label()))
                    .on_click(move |on, window, cx| {
                        let set = SetDeviceScope {
                            node_id: node_id.clone(),
                            key_hash: key_hash.clone(),
                            scope,
                            on: *on,
                        };
                        crate::workspace::dispatch(Box::new(set), window, cx)
                    }),
                )
                .child(
                    gpui::div()
                        .debug_selector(move || hint)
                        .min_w_0()
                        .text_size(crate::ui::META)
                        .text_color(theme.muted_foreground)
                        .child(scope.hint()),
                )
        }))
}
