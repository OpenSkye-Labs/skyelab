//! Changes, files and git on the environment (protocol 1.12): its thread's diff, file tree and file reads, its branch,
//! and Commit / Push / Pull / Open PR there. That machine runs each under its own folder binding; nothing here names an
//! account, a token or a config dir.

use skyelab_protocol::{
    Call, GIT_MORE_SINCE_MINOR, GIT_SINCE_MINOR, GitAt, GitOp, GitReply, MAX_LISTED_FILES, Reply,
    bounded_paths, plain_path,
};

use crate::{Client, Pending, too_old};

impl Client {
    /// Reads or acts on a thread's (or a project's) folder on the environment. Reads need this device's browse and
    /// run-threads scopes there, actions run threads (`not_permitted` otherwise). An environment older than 1.12, or
    /// one whose version isn't known yet, is never asked: it fails here with a `NotWired` error that says to update
    /// SkyeLab there. A listing comes back bounded, and a diff whose rows name files it doesn't list is refused.
    pub fn git(&self, at: GitAt, op: GitOp) -> Pending<GitReply> {
        // The `@` menu's files, the Files marks and branch switching came with 1.14.
        let (since, lacks) = match op.since_1_14() {
            true => (GIT_MORE_SINCE_MINOR, "file lists and branch switching"),
            false => (GIT_SINCE_MINOR, "changes and git"),
        };
        if self.hello().is_none_or(|h| h.protocol.minor < since) {
            let (tx, rx) = flume::bounded(1);
            let _ = tx.send(Err(too_old(&self.host, lacks)));
            return Pending(rx);
        }
        self.call(Call::Git { at, op }, |r| match r {
            Reply::Git(g) => match *g {
                GitReply::Changes(c) => c.consistent().then_some(GitReply::Changes(c)),
                GitReply::Dir(l) => Some(GitReply::Dir(l.bounded())),
                GitReply::Branch(b) => Some(GitReply::Branch(b.bounded())),
                GitReply::Files(f) => Some(GitReply::Files(bounded_paths(f))),
                GitReply::Status(mut f) => {
                    // Both names of a rename are kept only when plain; the list is cut as `files` is.
                    f.retain(|c| plain_path(&c.path));
                    for c in &mut f {
                        c.old_path = c.old_path.take().filter(|o| plain_path(o));
                    }
                    f.truncate(MAX_LISTED_FILES);
                    Some(GitReply::Status(f))
                }
                GitReply::Branches(b) => Some(GitReply::Branches(b.bounded())),
                other => Some(other),
            },
            _ => None,
        })
    }

    /// Speaks 1.14: the `@` menu's files, the Files marks and the branch picker can be offered.
    pub fn speaks_git_more(&self) -> bool {
        self.hello()
            .is_some_and(|h| h.protocol.minor >= GIT_MORE_SINCE_MINOR)
    }

    /// Speaks 1.12: a remote thread's Changes, Files and git actions can be offered.
    pub fn speaks_git(&self) -> bool {
        self.hello()
            .is_some_and(|h| h.protocol.minor >= GIT_SINCE_MINOR)
    }
}
