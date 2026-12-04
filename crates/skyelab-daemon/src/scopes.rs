//! Which scope each call needs (1.11), checked on this machine for every call after hello: a client never gates
//! itself. The match is exhaustive, so a new call can't compile until it names its scope.

use skyelab_core::DeviceScope;
use skyelab_protocol::{Call, ErrorCode, GitOp, RpcError};

use crate::access::{SharedAccess, Who, lock};
use crate::peers::{Peers, lock_peers};

/// The scopes `call` needs, all of them. Every call from before 1.11 needs [`DeviceScope::OperateThreads`], which every
/// approval had then, so nothing an older device did is lost and nothing new comes with it. Reading a folder's files
/// and diff (1.12) needs Browse folders and Run threads too: browsing alone never read a file's contents.
pub(crate) fn required(call: &Call) -> &'static [DeviceScope] {
    use DeviceScope::{AddProjects, BrowseFolders, OperateThreads, Terminal};
    match call {
        Call::BrowseFolder { .. } => &[BrowseFolders],
        Call::AddProject { .. } => &[AddProjects],
        Call::TerminalOpen { .. }
        | Call::TerminalWrite { .. }
        | Call::TerminalResize { .. }
        | Call::TerminalClose { .. } => &[Terminal],
        Call::Git { op, .. } => match op {
            GitOp::Changes { .. }
            | GitOp::FileDiff { .. }
            | GitOp::ListDir { .. }
            | GitOp::ReadFile { .. }
            | GitOp::Branch
            | GitOp::Files
            | GitOp::Status
            | GitOp::Branches => &[BrowseFolders, OperateThreads],
            GitOp::Commit { .. }
            | GitOp::Push
            | GitOp::Pull
            | GitOp::CreatePr { .. }
            | GitOp::Switch { .. }
            | GitOp::CreateBranch { .. } => &[OperateThreads],
        },
        Call::Hello { .. }
        | Call::ListProjects
        | Call::ListThreads { .. }
        | Call::ThreadEventsSince { .. }
        | Call::StartThread { .. }
        | Call::SendMessage { .. }
        | Call::Interrupt { .. }
        | Call::AnswerPermission { .. }
        | Call::AnswerQuestions { .. }
        | Call::ForwardPort { .. }
        | Call::StopForward { .. }
        | Call::OpenTunnel { .. }
        | Call::ShelveThread { .. }
        | Call::SubscribeShell
        | Call::Delegate { .. }
        | Call::SubscribeResources => &[OperateThreads],
    }
}

/// The refusal for the first scope `call` needs that the connection's approval lacks now.
pub(crate) fn refused(
    call: &Call,
    access: &SharedAccess,
    peers: &Peers,
    who: &Who,
) -> Option<RpcError> {
    (required(call).iter()).find_map(|scope| refusal(access, peers, who, *scope))
}

/// `None` when the connection's approval has `scope` now, else the refusal to send. Read at each call, so a change
/// in Settings applies to the next call without closing the connection.
pub(crate) fn refusal(
    access: &SharedAccess,
    peers: &Peers,
    who: &Who,
    scope: DeviceScope,
) -> Option<RpcError> {
    // Peers, then access, never both held: `access::check` nests them the other way.
    let approval = lock_peers(peers)
        .get(&who.peer_id)
        .and_then(|e| e.approval.clone());
    let granted = approval.is_some_and(|a| lock(access).scopes_of(&a).contains(&scope));
    (!granted).then(|| {
        RpcError::new(
            ErrorCode::NotPermitted,
            format!(
                "this device isn't allowed to {} on this machine: turn on “{}” for it in Settings → Sharing & \
                 access there",
                what(scope),
                scope.label()
            ),
        )
    })
}

fn what(scope: DeviceScope) -> &'static str {
    match scope {
        DeviceScope::OperateThreads => "list or run threads",
        DeviceScope::BrowseFolders => "browse folders",
        DeviceScope::AddProjects => "add projects",
        DeviceScope::Terminal => "open terminals",
        DeviceScope::Unknown => "do that",
    }
}

/// Whether the connection may still get thread data pushed (events, shell, resources): the same scope as reading it.
pub(crate) fn may_operate(access: &SharedAccess, peers: &Peers, who: &Who) -> bool {
    refusal(access, peers, who, DeviceScope::OperateThreads).is_none()
}
